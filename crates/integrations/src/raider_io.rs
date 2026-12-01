//! Raider.io: Mythic+ scores by season and role, and raid progression.
//!
//! Public, no authentication. An API key only raises the rate limit (200/min
//! without one, the tightest of the four services), so an unset key makes the
//! integration slower, never broken.

use std::collections::BTreeMap;
use std::sync::Arc;

use reqwest::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::http::{self, ApiError, Http};

const SERVICE: &str = "Raider.io";

/// Everything a recruiting lead wants and Blizzard won't give plainly.
pub const CHARACTER_FIELDS: &[&str] = &[
    "mythic_plus_scores_by_season:current",
    "raid_progression",
    "gear",
];

#[derive(Clone)]
pub struct RaiderIoConfig {
    pub api_key: Option<String>,
    pub base_url: String,
}

impl RaiderIoConfig {
    pub fn new(api_key: Option<String>) -> Self {
        Self {
            api_key,
            base_url: "https://raider.io/api/v1".into(),
        }
    }
}

impl Default for RaiderIoConfig {
    fn default() -> Self {
        Self::new(None)
    }
}

impl std::fmt::Debug for RaiderIoConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RaiderIoConfig")
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Clone)]
pub struct RaiderIo {
    http: Http,
    config: Arc<RaiderIoConfig>,
}

impl RaiderIo {
    pub fn new(http: Http, config: RaiderIoConfig) -> Self {
        Self {
            http,
            config: Arc::new(config),
        }
    }

    /// [`ApiError::NotFound`] when Raider.io has never crawled the character.
    pub async fn character_profile(
        &self,
        region: &str,
        realm: &str,
        name: &str,
        fields: &[&str],
    ) -> Result<RaiderIoCharacter, ApiError> {
        let fields = fields.join(",");
        self.get(
            "/characters/profile",
            &[
                ("region", region),
                ("realm", realm),
                ("name", name),
                ("fields", &fields),
            ],
        )
        .await
    }

    /// Select several seasons in one request, which is what makes backfilling
    /// a character's whole Mythic+ history a single call:
    /// `season_field(&["current", "season-tww-3"])` →
    /// `mythic_plus_scores_by_season:current:season-tww-3`.
    pub fn season_field(selectors: &[&str]) -> String {
        format!("mythic_plus_scores_by_season:{}", selectors.join(":"))
    }

    /// Any GET endpoint under the API root.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        let mut request = self
            .http
            .client
            .get(format!("{}{path}", self.config.base_url))
            .query(query);
        if let Some(key) = &self.config.api_key {
            request = request.query(&[("access_key", key)]);
        }
        let response = request
            .send()
            .await
            .map_err(|e| ApiError::from_reqwest(SERVICE, e))?;

        // Raider.io overloads 400: the message is the only way to tell "we
        // don't have that" from a request we built wrong.
        if response.status() == StatusCode::BAD_REQUEST {
            #[derive(Deserialize)]
            struct Body {
                #[serde(default)]
                message: String,
            }
            let message = response
                .json::<Body>()
                .await
                .map(|b| b.message)
                .unwrap_or_default();
            let detail = format!("{path}: {message}");
            let lower = message.to_lowercase();
            return Err(if lower.contains("could not find") {
                ApiError::NotFound {
                    service: SERVICE,
                    detail,
                }
            } else if lower.contains("unsupported") {
                ApiError::Unsupported {
                    service: SERVICE,
                    detail,
                }
            } else {
                ApiError::Rejected {
                    service: SERVICE,
                    detail,
                }
            });
        }
        http::json(SERVICE, path, Ok(response)).await
    }
}

/// The fields `RaiderIo::RefreshCharacter` reads.
#[derive(Debug, Clone, Deserialize)]
pub struct RaiderIoCharacter {
    pub name: String,
    pub realm: String,
    pub region: String,
    pub class: Option<String>,
    pub active_spec_name: Option<String>,
    /// `"DPS"`, `"HEALING"` or `"TANK"`.
    pub active_spec_role: Option<String>,
    /// An array, even for a single season, and not necessarily in the order
    /// requested.
    #[serde(default)]
    pub mythic_plus_scores_by_season: Vec<SeasonScores>,
    /// Keyed by raid slug.
    #[serde(default)]
    pub raid_progression: BTreeMap<String, RaidProgress>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SeasonScores {
    pub season: String,
    pub scores: RoleScores,
}

/// Raider.io also sends `spec_0`…`spec_3`; only the role scores are kept.
/// Zero means "no keys this season", not a score.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RoleScores {
    #[serde(default)]
    pub all: f64,
    #[serde(default)]
    pub dps: f64,
    #[serde(default)]
    pub healer: f64,
    #[serde(default)]
    pub tank: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RaidProgress {
    /// e.g. `"8/8 H"`, or `""` for a raid they never set foot in.
    pub summary: String,
    pub total_bosses: u32,
    #[serde(default)]
    pub normal_bosses_killed: u32,
    #[serde(default)]
    pub heroic_bosses_killed: u32,
    #[serde(default)]
    pub mythic_bosses_killed: u32,
}
