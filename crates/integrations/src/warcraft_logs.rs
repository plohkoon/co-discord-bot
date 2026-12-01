//! Warcraft Logs v2: parse percentiles, i.e. how well someone actually plays.
//!
//! GraphQL over one POST endpoint, on a client-credentials token. Two quirks
//! shape the client:
//!
//! - **Failures arrive inside HTTP 200.** The `errors` array is read and
//!   classified by message; a 200 proves nothing on its own.
//! - **Rate limits are points, not requests** (3,600/hour), and a query costs
//!   more the more it asks for. Running out is an error inside a 200 too.

use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::http::{self, ApiError, Credentials, Http, TokenCache};

const SERVICE: &str = "Warcraft Logs";

#[derive(Debug, Clone)]
pub struct WarcraftLogsConfig {
    pub credentials: Credentials,
    pub api_url: String,
    pub token_url: String,
}

impl WarcraftLogsConfig {
    pub fn new(credentials: Credentials) -> Self {
        Self {
            credentials,
            api_url: "https://www.warcraftlogs.com/api/v2/client".into(),
            token_url: "https://www.warcraftlogs.com/oauth/token".into(),
        }
    }
}

/// Points used and left this hour.
pub const RATE_LIMIT: &str =
    "query { rateLimitData { limitPerHour pointsSpentThisHour pointsResetIn } }";

/// `zoneRankings` is a JSON scalar: it takes arguments but has no
/// sub-selection, and comes back as an object parsed by the caller. Left
/// without `difficulty`, it answers for the hardest one the character cleared.
pub const CHARACTER_ZONE_RANKINGS: &str = r#"
query($name: String!, $serverSlug: String!, $serverRegion: String!,
      $zoneID: Int, $difficulty: Int, $metric: CharacterPageRankingMetricType) {
  characterData {
    character(name: $name, serverSlug: $serverSlug, serverRegion: $serverRegion) {
      id
      name
      classID
      hidden
      zoneRankings(zoneID: $zoneID, difficulty: $difficulty, metric: $metric)
    }
  }
}"#;

#[derive(Clone)]
pub struct WarcraftLogs {
    http: Http,
    config: Arc<WarcraftLogsConfig>,
    token: Arc<TokenCache>,
}

impl WarcraftLogs {
    pub fn new(http: Http, config: WarcraftLogsConfig) -> Self {
        Self {
            http,
            config: Arc::new(config),
            token: Arc::default(),
        }
    }

    pub async fn rate_limit(&self) -> Result<RateLimitData, ApiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            rate_limit_data: RateLimitData,
        }
        Ok(self
            .query::<Data>(RATE_LIMIT, json!({}))
            .await?
            .rate_limit_data)
    }

    /// [`ApiError::NotFound`] for someone who has never been in a logged raid,
    /// which is common and not a failure.
    pub async fn character_zone_rankings(
        &self,
        name: &str,
        server_slug: &str,
        region: &str,
        zone_id: Option<u32>,
    ) -> Result<CharacterRankings, ApiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            character_data: CharacterData,
        }
        #[derive(Deserialize)]
        struct CharacterData {
            character: Option<CharacterRankings>,
        }
        let variables = json!({
            "name": name,
            "serverSlug": server_slug,
            "serverRegion": region.to_uppercase(),
            "zoneID": zone_id,
            "metric": "default",
        });
        self.query::<Data>(CHARACTER_ZONE_RANKINGS, variables)
            .await?
            .character_data
            .character
            .ok_or_else(|| ApiError::NotFound {
                service: SERVICE,
                detail: format!("character {name}-{server_slug}"),
            })
    }

    /// Run any query and return its `data`, typed.
    pub async fn query<T: DeserializeOwned>(
        &self,
        document: &str,
        variables: Value,
    ) -> Result<T, ApiError> {
        let body = json!({ "query": document, "variables": variables });
        for attempt in 0..2 {
            let token = self
                .token
                .get(
                    &self.http,
                    SERVICE,
                    &self.config.token_url,
                    &self.config.credentials,
                )
                .await?;
            let response = self
                .http
                .client
                .post(&self.config.api_url)
                .bearer_auth(token)
                .json(&body)
                .send()
                .await;
            let result = match http::json::<GraphQlResponse<T>>(SERVICE, "graphql", response).await
            {
                Ok(payload) => payload.into_data(),
                Err(error) => Err(error),
            };
            match result {
                Err(ApiError::Unauthorized { .. }) if attempt == 0 => self.token.invalidate().await,
                result => return result,
            }
        }
        unreachable!("the second attempt always returns")
    }
}

#[derive(Deserialize)]
struct GraphQlResponse<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GraphQlError>,
}

#[derive(Deserialize)]
struct GraphQlError {
    #[serde(default)]
    message: String,
}

impl<T> GraphQlResponse<T> {
    fn into_data(self) -> Result<T, ApiError> {
        if !self.errors.is_empty() {
            let detail = self
                .errors
                .into_iter()
                .map(|e| e.message)
                .collect::<Vec<_>>()
                .join("; ");
            let lower = detail.to_lowercase();
            return Err(
                if lower.contains("rate limit")
                    || (lower.contains("exceeded") && lower.contains("points"))
                {
                    ApiError::RateLimited {
                        service: SERVICE,
                        retry_after: None,
                    }
                } else if lower.contains("unauthenticated") || lower.contains("unauthorized") {
                    ApiError::Unauthorized {
                        service: SERVICE,
                        detail,
                    }
                } else {
                    ApiError::Rejected {
                        service: SERVICE,
                        detail,
                    }
                },
            );
        }
        self.data.ok_or_else(|| ApiError::Rejected {
            service: SERVICE,
            detail: "GraphQL response had no data".into(),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitData {
    pub limit_per_hour: u32,
    pub points_spent_this_hour: f64,
    /// Seconds until the hour's budget resets.
    pub points_reset_in: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterRankings {
    pub id: u64,
    pub name: String,
    #[serde(rename = "classID")]
    pub class_id: u32,
    /// The player hid their logs; rankings will be empty.
    pub hidden: bool,
    /// Opaque JSON: `bestPerformanceAverage`, `medianPerformanceAverage`,
    /// `allStars` (one entry per partition, not per spec), `rankings`. Parsed
    /// where it's used, as in Rails.
    pub zone_rankings: Value,
}
