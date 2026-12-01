//! Blizzard's Battle.net API, on the app's client-credentials token: public
//! game and character data, which after an account link is everything
//! (CLAUDE.md, "The token constraint drives the whole design"). The user-token
//! half, the one-time ownership ceremony, arrives with Phase 6's account
//! linking.

use std::sync::Arc;

use reqwest::Url;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::http::{self, ApiError, Credentials, Http, TokenCache};

const SERVICE: &str = "Battle.net";

#[derive(Debug, Clone)]
pub struct BattleNetConfig {
    pub credentials: Credentials,
    /// API host per region; `{region}` is replaced, e.g.
    /// `https://{region}.api.blizzard.com`.
    pub api_url: String,
    pub token_url: String,
}

impl BattleNetConfig {
    pub fn new(credentials: Credentials) -> Self {
        Self {
            credentials,
            api_url: "https://{region}.api.blizzard.com".into(),
            token_url: "https://oauth.battle.net/token".into(),
        }
    }
}

/// Regions with their own API host and namespaces. China is a separate
/// Blizzard deployment with separate credentials, and isn't supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Us,
    Eu,
    Kr,
    Tw,
}

impl Region {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Us => "us",
            Self::Eu => "eu",
            Self::Kr => "kr",
            Self::Tw => "tw",
        }
    }

    /// Like the Rails client, anything unrecognised is US rather than an error
    /// (a stored region of `""` or `"cn"` must not break a refresh).
    pub fn parse_or_us(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "eu" => Self::Eu,
            "kr" => Self::Kr,
            "tw" => Self::Tw,
            _ => Self::Us,
        }
    }
}

/// Which of Blizzard's data partitions an endpoint lives in. Getting it wrong
/// is a 404, so each method names its own.
#[derive(Debug, Clone, Copy)]
pub enum Namespace {
    /// Characters, guilds, accounts.
    Profile,
    /// Data that changes with patches: professions, PvP tiers.
    Static,
    /// Data that changes constantly: token price, PvP seasons.
    Dynamic,
}

impl Namespace {
    fn prefix(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Static => "static",
            Self::Dynamic => "dynamic",
        }
    }
}

#[derive(Clone)]
pub struct BattleNet {
    http: Http,
    config: Arc<BattleNetConfig>,
    token: Arc<TokenCache>,
}

impl BattleNet {
    pub fn new(http: Http, config: BattleNetConfig) -> Self {
        Self {
            http,
            config: Arc::new(config),
            token: Arc::default(),
        }
    }

    /// A character's public profile. `name` is matched case-insensitively.
    /// A rename or realm transfer reads as [`ApiError::NotFound`].
    pub async fn character_profile(
        &self,
        region: Region,
        realm_slug: &str,
        name: &str,
    ) -> Result<CharacterProfile, ApiError> {
        let name = name.to_lowercase();
        self.get(
            region,
            &["profile", "wow", "character", realm_slug, &name],
            Namespace::Profile,
        )
        .await
    }

    /// The WoW Token's current price.
    pub async fn token_price(&self, region: Region) -> Result<TokenPrice, ApiError> {
        self.get(
            region,
            &["data", "wow", "token", "index"],
            Namespace::Dynamic,
        )
        .await
    }

    /// Any GET endpoint, so a new one doesn't need a new method first. Each
    /// segment is percent-encoded (`Ünstable` → `%C3%9Cnstable`).
    pub async fn get<T: DeserializeOwned>(
        &self,
        region: Region,
        segments: &[&str],
        namespace: Namespace,
    ) -> Result<T, ApiError> {
        let mut url = Url::parse(&self.config.api_url.replace("{region}", region.as_str()))
            .map_err(|e| rejected(format!("bad api_url: {e}")))?;
        url.path_segments_mut()
            .map_err(|()| rejected("api_url can't take a path".into()))?
            .pop_if_empty()
            .extend(segments);
        url.query_pairs_mut()
            .append_pair(
                "namespace",
                &format!("{}-{}", namespace.prefix(), region.as_str()),
            )
            .append_pair("locale", "en_US");
        let path = url.path().to_owned();

        // One retry with a fresh token if the cached one was refused (it
        // expired early, or the secret was rotated).
        for attempt in 0..2 {
            let token = self.token().await?;
            let response = self
                .http
                .client
                .get(url.clone())
                .bearer_auth(token)
                .send()
                .await;
            match http::json(SERVICE, &path, response).await {
                Err(ApiError::Unauthorized { .. }) if attempt == 0 => self.token.invalidate().await,
                result => return result,
            }
        }
        unreachable!("the second attempt always returns")
    }

    async fn token(&self) -> Result<String, ApiError> {
        self.token
            .get(
                &self.http,
                SERVICE,
                &self.config.token_url,
                &self.config.credentials,
            )
            .await
    }
}

fn rejected(detail: String) -> ApiError {
    ApiError::Rejected {
        service: SERVICE,
        detail,
    }
}

/// The fields `BattleNet::RefreshCharacter` reads. Most are optional because
/// Blizzard leaves them out for low-level or long-inactive characters.
#[derive(Debug, Clone, Deserialize)]
pub struct CharacterProfile {
    pub id: u64,
    pub name: String,
    pub level: u32,
    pub equipped_item_level: Option<u32>,
    pub average_item_level: Option<u32>,
    /// Milliseconds since the epoch.
    pub last_login_timestamp: Option<i64>,
    pub character_class: Option<Named>,
    pub race: Option<Named>,
    pub active_spec: Option<Named>,
    pub guild: Option<Named>,
    pub realm: Realm,
    pub faction: Option<Faction>,
}

/// A reference with a display name (with `locale=en_US`, a plain string).
#[derive(Debug, Clone, Deserialize)]
pub struct Named {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Realm {
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Faction {
    /// `"ALLIANCE"` or `"HORDE"`.
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TokenPrice {
    /// In copper; divide by 10,000 for gold.
    pub price: u64,
    /// Blizzard's own timestamp (ms), which is what keys a price history.
    pub last_updated_timestamp: i64,
}
