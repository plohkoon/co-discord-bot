//! Gateway events through to their effects, with a fake Discord REST API.
//! The websocket itself isn't faked: events are fed to `dispatch` directly.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::post;
use chrono::Utc;
use co_core::database::{Database, DatabaseConfig};
use co_integrations::discord::{DiscordConfig, install_crypto_provider, rest_client};
use co_jobs::{JobStatus, Queue};
use serde_json::{Value, json};
use twilight_gateway::Event;
use twilight_model::gateway::payload::incoming::InteractionCreate;

use crate::bot::Bot;
use crate::events::dispatch;

type Seen = Arc<Mutex<Vec<(String, Value)>>>;

async fn fake_discord() -> (String, Seen) {
    let seen = Seen::default();
    let app = Router::new()
        .route(
            "/api/v10/interactions/{id}/{token}/callback",
            post(
                |State(seen): State<Seen>,
                 Path((id, _)): Path<(String, String)>,
                 body: axum::Json<Value>| async move {
                    seen.lock().unwrap().push((id, body.0));
                    axum::http::StatusCode::NO_CONTENT
                },
            ),
        )
        .with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (address, seen)
}

fn bot(proxy: String, dir: &tempfile::TempDir) -> Bot {
    install_crypto_provider();
    let url = dir
        .path()
        .join("jobs.sqlite3")
        .to_string_lossy()
        .into_owned();
    let db = Database::connect(&DatabaseConfig { url, pool_size: 2 }).unwrap();
    co_jobs::migrate(&db).unwrap();
    let http = rest_client(&DiscordConfig {
        token: "test-token".into(),
        api_proxy: Some(proxy),
    });
    Bot::new(http, db.clone(), Queue::new(db))
}

/// A `/ping` interaction as the gateway delivers it.
fn ping_interaction() -> Event {
    let payload = json!({
        "id": "1100000000000000001",
        "application_id": "1100000000000000002",
        "type": 2,
        "token": "interaction-token",
        "version": 1,
        "guild_id": "1234567890123456789",
        "channel_id": "1100000000000000003",
        "user": { "id": "1100000000000000004", "username": "tester", "discriminator": "0", "avatar": null },
        "data": { "id": "1100000000000000005", "name": "ping", "type": 1 },
        "entitlements": [],
        "authorizing_integration_owners": {},
        "attachment_size_limit": 10485760,
    });
    Event::InteractionCreate(Box::new(InteractionCreate(
        serde_json::from_value(payload).expect("interaction payload"),
    )))
}

#[tokio::test]
async fn ping_replies_at_once_and_queues_the_followup() {
    let (address, seen) = fake_discord().await;
    let dir = tempfile::tempdir().unwrap();
    let bot = bot(address, &dir);
    let before = Utc::now();

    dispatch(
        bot.clone(),
        ping_interaction(),
        Some(std::time::Duration::from_millis(42)),
    )
    .await;

    let (interaction_id, body) = seen.lock().unwrap().remove(0);
    assert_eq!(interaction_id, "1100000000000000001");
    assert_eq!(body["type"], 4, "a message reply");
    assert_eq!(body["data"]["flags"], 64, "ephemeral");
    assert!(body["data"]["content"].as_str().unwrap().contains("42 ms"));

    let job = bot
        .jobs
        .get(1)
        .await
        .unwrap()
        .expect("follow-up job queued");
    assert_eq!(job.kind, "discord.ping_followup");
    assert_eq!(job.status, JobStatus::Pending);
    let delay = job.run_at.and_utc() - before;
    assert!(
        delay.num_milliseconds() >= 2900,
        "runs ~3s later, got {delay}"
    );
    let args: Value = serde_json::from_str(&job.args).unwrap();
    assert_eq!(args["application_id"], "1100000000000000002");
    assert_eq!(args["interaction_token"], "interaction-token");
}
