//! wowaudit: a raid team's own roster, signups and attendance.
//!
//! Keyed per raid team, not per app: a team admin issues the key and it's
//! stored on `teams.wowaudit_api_key`, so callers pass it in. Auth is the bare
//! key in `Authorization`, with no `Bearer` prefix. wowaudit's 401 is the same
//! for a wrong, malformed or missing key, so a failure never says which.

use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::http::{self, ApiError, Http};

const SERVICE: &str = "wowaudit";

#[derive(Debug, Clone)]
pub struct WowAuditConfig {
    pub base_url: String,
}

impl Default for WowAuditConfig {
    fn default() -> Self {
        Self {
            base_url: "https://wowaudit.com/v1".into(),
        }
    }
}

/// One team's key. Debug never prints it.
#[derive(Clone)]
pub struct TeamKey(String);

impl TeamKey {
    /// `None` for a blank key: no request could succeed with it.
    pub fn new(key: &str) -> Option<Self> {
        let key = key.trim();
        (!key.is_empty()).then(|| Self(key.to_owned()))
    }
}

impl fmt::Debug for TeamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TeamKey([redacted])")
    }
}

#[derive(Clone)]
pub struct WowAudit {
    http: Http,
    config: Arc<WowAuditConfig>,
}

impl WowAudit {
    pub fn new(http: Http, config: WowAuditConfig) -> Self {
        Self {
            http,
            config: Arc::new(config),
        }
    }

    /// The team the key belongs to. The cheapest call, so it doubles as the
    /// check that a key works. Its shape isn't pinned down yet, so it stays
    /// untyped.
    pub async fn team(&self, key: &TeamKey) -> Result<Value, ApiError> {
        self.get(key, "/team").await
    }

    /// The team's roster: a top-level array, not an object.
    pub async fn characters(&self, key: &TeamKey) -> Result<Vec<RosterCharacter>, ApiError> {
        self.get(key, "/characters").await
    }

    /// Any GET endpoint under the API root.
    pub async fn get<T: DeserializeOwned>(&self, key: &TeamKey, path: &str) -> Result<T, ApiError> {
        let response = self
            .http
            .client
            .get(format!("{}{path}", self.config.base_url))
            .header("Authorization", &key.0)
            .header("Accept", "application/json")
            .send()
            .await;
        http::json(SERVICE, path, response).await
    }
}

/// wowaudit's own character ids; it doesn't publish Blizzard's, so matching
/// to a `wow_characters` row is by normalised name + realm.
#[derive(Debug, Clone, Deserialize)]
pub struct RosterCharacter {
    pub id: u64,
    pub name: String,
    pub realm: Option<String>,
    pub class: Option<String>,
    pub role: Option<String>,
}
