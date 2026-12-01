//! Jobs that talk to Discord over REST.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use twilight_http::error::ErrorType;
use twilight_model::channel::message::MessageFlags;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

use crate::job::{Job, JobContext, JobError};

/// The second half of `/ping`: proves a job enqueued by the gateway survives
/// a trip through the queue and can reach Discord over REST. Posts an
/// ephemeral follow-up to the original interaction.
///
/// The interaction token is a credential, but a short-lived one (Discord
/// accepts it for 15 minutes); the row holding it is pruned with the rest.
#[derive(Debug, Serialize, Deserialize)]
pub struct PingFollowup {
    pub application_id: Id<ApplicationMarker>,
    pub interaction_token: String,
    pub enqueued_at: DateTime<Utc>,
    pub run_at: DateTime<Utc>,
}

impl Job for PingFollowup {
    const KIND: &'static str = "discord.ping_followup";
    const MAX_ATTEMPTS: u32 = 3;
    const TIMEOUT: Duration = Duration::from_secs(30);

    async fn perform(self, ctx: JobContext) -> Result<(), JobError> {
        let ran_at = Utc::now();
        let content = format!(
            "…and the job queue works too: queued for +{:.1}s, picked up {:.1}s late.",
            seconds(self.run_at - self.enqueued_at),
            seconds(ran_at - self.run_at),
        );
        ctx.discord()?
            .interaction(self.application_id)
            .create_followup(&self.interaction_token)
            .content(&content)
            .flags(MessageFlags::EPHEMERAL)
            .await
            .map_err(|error| match error.kind() {
                // The token expired or the interaction is gone: retrying is
                // pointless. Anything else (a 5xx, a timeout) may pass.
                ErrorType::Response { status, .. } if status.get() == 404 => JobError::fail(error),
                _ => JobError::from(error),
            })?;
        Ok(())
    }
}

fn seconds(delta: chrono::TimeDelta) -> f64 {
    delta.num_milliseconds() as f64 / 1000.0
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::{Path, State};
    use axum::http::StatusCode;
    use axum::routing::post;
    use co_core::database::{Database, DatabaseConfig};
    use co_integrations::discord::{DiscordConfig, install_crypto_provider, rest_client};
    use serde_json::Value;

    use super::*;
    use crate::queue::Queue;

    type Seen = Arc<Mutex<Vec<(String, Value)>>>;

    /// A stand-in for Discord's webhook endpoint that answers `status`.
    async fn fake_discord(status: StatusCode) -> (String, Seen) {
        let seen = Seen::default();
        let app = Router::new()
            .route(
                "/api/v10/webhooks/{application}/{token}",
                post(
                    move |State(seen): State<Seen>,
                          Path((_, token)): Path<(String, String)>,
                          body: axum::Json<Value>| async move {
                        seen.lock().unwrap().push((token, body.0));
                        (
                            status,
                            axum::Json(serde_json::json!({ "message": "", "code": 0 })),
                        )
                    },
                ),
            )
            .with_state(seen.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (address, seen)
    }

    fn context(proxy: String) -> (JobContext, tempfile::TempDir) {
        install_crypto_provider();
        let dir = tempfile::tempdir().unwrap();
        let url = dir
            .path()
            .join("jobs.sqlite3")
            .to_string_lossy()
            .into_owned();
        let db = Database::connect(&DatabaseConfig { url, pool_size: 1 }).unwrap();
        let discord = rest_client(&DiscordConfig {
            token: "test-token".into(),
            api_proxy: Some(proxy),
        });
        let ctx = JobContext {
            queue: Queue::new(db.clone()),
            db,
            discord: Some(discord),
            integrations: co_integrations::Integrations::new(Default::default()),
        };
        (ctx, dir)
    }

    fn ping() -> PingFollowup {
        let now = Utc::now();
        PingFollowup {
            application_id: Id::new(42),
            interaction_token: "interaction-token".into(),
            enqueued_at: now,
            run_at: now + chrono::TimeDelta::seconds(3),
        }
    }

    #[tokio::test]
    async fn posts_an_ephemeral_followup_to_the_interaction() {
        let (address, seen) = fake_discord(StatusCode::OK).await;
        let (ctx, _dir) = context(address);

        ping().perform(ctx).await.unwrap();

        let seen = seen.lock().unwrap();
        let (token, body) = &seen[0];
        assert_eq!(token, "interaction-token");
        assert!(
            body["content"]
                .as_str()
                .unwrap()
                .contains("queued for +3.0s")
        );
        assert_eq!(body["flags"], MessageFlags::EPHEMERAL.bits());
    }

    #[tokio::test]
    async fn an_expired_interaction_is_not_retried() {
        let (address, _) = fake_discord(StatusCode::NOT_FOUND).await;
        let (ctx, _dir) = context(address);

        let error = ping().perform(ctx).await.unwrap_err();
        assert!(matches!(error, JobError::Fail(_)), "got {error:?}");
    }

    #[tokio::test]
    async fn a_discord_outage_is_retried() {
        let (address, _) = fake_discord(StatusCode::BAD_GATEWAY).await;
        let (ctx, _dir) = context(address);

        let error = ping().perform(ctx).await.unwrap_err();
        assert!(matches!(error, JobError::Retry(_)), "got {error:?}");
    }
}
