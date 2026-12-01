//! The Discord REST client, shared by the gateway, web handlers and jobs.
//!
//! This is `twilight_http::Client` as is: it already does what an integration
//! client should (authentication, per-route rate limiting, typed requests and
//! error translation), so wrapping it would only rename its methods. What
//! lives here is how the application builds one.
//!
//! The REST client is independent of the gateway (RUST_MIGRATION.md §12.3):
//! anything holding one can call Discord, whether or not a gateway session is
//! running in this process.

use std::sync::Arc;

pub use twilight_http::Client;

#[derive(Clone)]
pub struct DiscordConfig {
    /// Bot token for a Discord application dedicated to the Rust app.
    pub token: String,
    /// Send REST requests to this `host[:port]` over plain HTTP instead of to
    /// `https://discord.com`: a fake server in tests, or twilight's
    /// rate-limiting http-proxy (which is why the client's own rate limiter
    /// is switched off when this is set).
    pub api_proxy: Option<String>,
}

// The token is a credential: keep it out of `{:?}` and therefore out of logs.
impl std::fmt::Debug for DiscordConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordConfig")
            .field("token", &"[redacted]")
            .field("api_proxy", &self.api_proxy)
            .finish()
    }
}

/// One client for the whole process. Cloning the `Arc` shares its rate-limit
/// buckets, which is the point: two clients would each think they had the
/// full budget.
pub fn rest_client(config: &DiscordConfig) -> Arc<Client> {
    let mut builder = Client::builder().token(config.token.clone());
    if let Some(url) = &config.api_proxy {
        builder = builder.proxy(url.clone(), true).ratelimiter(None);
    }
    Arc::new(builder.build())
}

/// twilight's TLS stack (rustls) leaves choosing a crypto backend to the
/// application. Call once at startup, before any Discord connection; calling
/// it again is harmless.
pub fn install_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}
