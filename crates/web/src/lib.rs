//! HTTP: Axum routes, Inertia rendering, and (from Phase 3) authentication.
//!
//! Handlers stay thin: extract input, call `co-core`, build props.

pub mod assets;
mod dashboard;
mod error;
pub mod inertia;
mod state;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::routing::get;
use co_core::database::Database;
use tokio_util::sync::CancellationToken;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

pub use assets::{AssetSource, Assets};
pub use state::AppState;

#[derive(Debug, Clone)]
pub struct WebConfig {
    pub bind: SocketAddr,
    pub assets: AssetSource,
}

impl AppState {
    pub fn new(db: Database, assets: Assets) -> Self {
        Self {
            db,
            assets: Arc::new(assets),
        }
    }
}

pub fn router(state: AppState) -> Router {
    // Built files have content hashes in their names, so they can be cached
    // for good; everything else in the static dir (icons) revalidates.
    let hashed_assets = Router::new()
        .fallback_service(ServeDir::new(state.assets.static_dir.join("assets")))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ));

    Router::new()
        .route("/up", get(health))
        .merge(dashboard::routes())
        .nest_service("/assets", hashed_assets)
        .fallback_service(ServeDir::new(&state.assets.static_dir))
        .layer(CompressionLayer::new())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(state)
}

/// Liveness, like Rails' `/up`: 200 once the app has booted. Deliberately
/// doesn't touch the database, matching Rails, so a slow query can't fail
/// Fly's health check and restart the machine.
async fn health() -> &'static str {
    "OK"
}

/// Serve until `shutdown` is cancelled, then finish in-flight requests.
pub async fn serve(
    config: WebConfig,
    state: AppState,
    shutdown: CancellationToken,
) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    tracing::info!(address = %listener.local_addr()?, "web server listening");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown.cancelled_owned())
        .await
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use diesel::RunQueryDsl;
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    fn assets() -> Assets {
        Assets {
            head_tags: String::new(),
            version: "test".into(),
            static_dir: PathBuf::from("/nonexistent"),
        }
    }

    #[tokio::test]
    async fn up_answers_ok() {
        let (db, _dir) = co_core::testing::database();
        let response = router(AppState::new(db, assets()))
            .oneshot(Request::get("/up").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn home_lists_installed_guilds_with_string_ids() {
        let (db, _dir) = co_core::testing::database();
        db.run(|conn| {
            diesel::sql_query(
                "INSERT INTO guilds (id, name, created_at, updated_at) VALUES
                   (1234567890123456789, 'Raid Night', '2026-01-01 00:00:00', '2026-01-01 00:00:00');
                 ",
            )
            .execute(conn)?;
            diesel::sql_query(
                "INSERT INTO teams (guild_id, name, officer_role_id, review_channel_id, team_role_id,
                                    created_at, updated_at)
                 VALUES (1234567890123456789, 'Mythic', 1, 2, 3, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
            )
            .execute(conn)
        })
        .await
        .unwrap();

        let response = router(AppState::new(db, assets()))
            .oneshot(
                Request::get("/")
                    .header("x-inertia", "true")
                    .header("x-inertia-version", "test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let page: Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(page["component"], "Home");
        assert_eq!(
            page["props"]["guilds"],
            serde_json::json!([{ "id": "1234567890123456789", "name": "Raid Night", "teamCount": 1 }])
        );
    }
}
