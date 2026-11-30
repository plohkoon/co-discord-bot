//! co-bot: one process hosting the web app (and, as the migration proceeds,
//! the Discord gateway and background jobs). See RUST_MIGRATION.md.

mod config;
mod supervisor;

use anyhow::{Context, Result};
use co_core::database::Database;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::supervisor::Supervisor;

#[tokio::main]
async fn main() -> Result<()> {
    // `.env.rust`, not `.env`: that one is the Rails app's (RUST_MIGRATION.md §15).
    let env_file = dotenvy::from_filename(".env.rust").ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    if let Some(path) = env_file {
        tracing::debug!(path = %path.display(), "loaded environment file");
    }

    let config = Config::from_env()?;
    let db = Database::connect(&config.database)
        .with_context(|| format!("opening database {}", config.database.url))?;
    let assets = co_web::Assets::load(&config.web.assets)?;
    tracing::info!(database = %config.database.url, assets = ?config.web.assets, "starting co-bot");

    let mut supervisor = Supervisor::new();
    let state = co_web::AppState::new(db, assets);
    supervisor.spawn(
        "web",
        co_web::serve(config.web, state, supervisor.shutdown_token()),
    );
    supervisor.run().await
}
