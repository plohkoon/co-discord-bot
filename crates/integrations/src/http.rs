//! What every external API client shares: one HTTP client, one error type,
//! and a cache for OAuth client-credentials tokens.

use std::fmt;
use std::time::{Duration, Instant};

use reqwest::{Response, StatusCode, header};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;

/// One connection pool for every API. Cheap to clone.
#[derive(Clone)]
pub struct Http {
    pub(crate) client: reqwest::Client,
}

impl Http {
    pub fn new() -> Self {
        crate::discord::install_crypto_provider();
        let client = reqwest::Client::builder()
            // Generic on purpose: nothing identifying the deployment or its owner.
            .user_agent("co-bot")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .expect("build the HTTP client");
        Self { client }
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

/// How a call to an external API failed, sorted by what the caller should do
/// about it rather than by HTTP status. Each service maps its own quirks onto
/// these (Raider.io's 400 for an unknown character is `NotFound`, Warcraft
/// Logs' errors inside a 200 are classified by message).
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Credentials for this service aren't set.
    #[error("{service} is not configured")]
    NotConfigured { service: &'static str },
    /// The thing asked about doesn't exist there. Usually an answer, not a
    /// failure: a character Raider.io never crawled, a renamed character.
    #[error("{service}: not found ({detail})")]
    NotFound {
        service: &'static str,
        detail: String,
    },
    /// Credentials refused. Clients already retry once with a fresh token,
    /// so seeing this means the id/secret/key itself is wrong.
    #[error("{service}: unauthorized ({detail})")]
    Unauthorized {
        service: &'static str,
        detail: String,
    },
    /// Over the service's rate limit; `retry_after` when it said how long.
    #[error("{service}: rate limited")]
    RateLimited {
        service: &'static str,
        retry_after: Option<Duration>,
    },
    /// Raider.io's "unsupported expansion": the end of an expected probe.
    #[error("{service}: unsupported ({detail})")]
    Unsupported {
        service: &'static str,
        detail: String,
    },
    /// The service is down or slow: a 5xx, a timeout, a dropped connection.
    #[error("{service}: unavailable ({detail})")]
    Unavailable {
        service: &'static str,
        detail: String,
    },
    /// Anything else: a 4xx we didn't expect, or a body that doesn't parse.
    /// Repeating the same request won't help.
    #[error("{service}: request rejected ({detail})")]
    Rejected {
        service: &'static str,
        detail: String,
    },
}

impl ApiError {
    /// Whether the same request might succeed later.
    pub fn is_transient(&self) -> bool {
        matches!(self, Self::RateLimited { .. } | Self::Unavailable { .. })
    }

    /// Map a non-success status onto the error kinds. `detail` must not
    /// contain credentials: pass a path, never a full URL with a key in it.
    pub(crate) fn from_status(
        service: &'static str,
        status: StatusCode,
        retry_after: Option<Duration>,
        detail: String,
    ) -> Self {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                Self::Unauthorized { service, detail }
            }
            StatusCode::NOT_FOUND => Self::NotFound { service, detail },
            StatusCode::TOO_MANY_REQUESTS => Self::RateLimited {
                service,
                retry_after,
            },
            s if s.is_server_error() => Self::Unavailable {
                service,
                detail: format!("{detail} -> HTTP {}", s.as_u16()),
            },
            s => Self::Rejected {
                service,
                detail: format!("{detail} -> HTTP {}", s.as_u16()),
            },
        }
    }

    /// A transport failure. The URL is stripped first: some carry an API key
    /// in the query string, and reqwest puts the URL in its error message.
    pub(crate) fn from_reqwest(service: &'static str, error: reqwest::Error) -> Self {
        let decode = error.is_decode();
        let detail = error.without_url().to_string();
        if decode {
            Self::Rejected { service, detail }
        } else {
            Self::Unavailable { service, detail }
        }
    }
}

/// `Retry-After` in seconds, the only form these services send.
pub(crate) fn retry_after(response: &Response) -> Option<Duration> {
    response
        .headers()
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
        .map(Duration::from_secs)
}

/// Check the status, then parse the body as `T`. `detail` names the request
/// in errors (a path, never a URL with credentials).
pub(crate) async fn json<T: DeserializeOwned>(
    service: &'static str,
    detail: &str,
    response: Result<Response, reqwest::Error>,
) -> Result<T, ApiError> {
    let response = response.map_err(|e| ApiError::from_reqwest(service, e))?;
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::from_status(
            service,
            status,
            retry_after(&response),
            detail.to_owned(),
        ));
    }
    response
        .json()
        .await
        .map_err(|e| ApiError::from_reqwest(service, e))
}

/// An id/secret pair. Debug never prints the secret.
#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("client_id", &self.client_id)
            .field("client_secret", &"[redacted]")
            .finish()
    }
}

/// Upper bound on how long a token is reused, whatever its expiry says. The
/// Rails clients re-mint hourly so a rotated or revoked secret shows up fast;
/// this keeps that behaviour.
const MAX_TOKEN_AGE: Duration = Duration::from_secs(3600);
/// Renew this long before the stated expiry, so a token can't lapse mid-call.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// A client-credentials access token, fetched on first use and shared by
/// every caller in the process. The lock is held while fetching, so a burst
/// of jobs mints one token, not one each.
#[derive(Default)]
pub(crate) struct TokenCache {
    current: Mutex<Option<(String, Instant)>>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

impl TokenCache {
    pub(crate) async fn get(
        &self,
        http: &Http,
        service: &'static str,
        token_url: &str,
        credentials: &Credentials,
    ) -> Result<String, ApiError> {
        let mut current = self.current.lock().await;
        if let Some((token, expires)) = current.as_ref()
            && Instant::now() < *expires
        {
            return Ok(token.clone());
        }

        let response = http
            .client
            .post(token_url)
            .basic_auth(&credentials.client_id, Some(&credentials.client_secret))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await;
        let fresh: TokenResponse = json(service, "token", response).await?;
        let lifetime = fresh
            .expires_in
            .map_or(MAX_TOKEN_AGE, |s| {
                Duration::from_secs(s).saturating_sub(EXPIRY_MARGIN)
            })
            .min(MAX_TOKEN_AGE);
        tracing::debug!(service, ?lifetime, "minted access token");
        *current = Some((fresh.access_token.clone(), Instant::now() + lifetime));
        Ok(fresh.access_token)
    }

    /// Drop the cached token after the API refused it, so the next call mints
    /// a new one.
    pub(crate) async fn invalidate(&self) {
        *self.current.lock().await = None;
    }
}
