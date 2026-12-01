//! co-bot: one process hosting the web app, the job worker and scheduler, and
//! the Discord gateway. See RUST_MIGRATION.md.
//!
//! This is the composition root: it builds the shared handles (database
//! pools, the job queue, the Discord REST client) and hands each subsystem
//! the ones it needs. Subsystems never call each other; they meet in the
//! database and the queue.

mod config;
mod supervisor;

use anyhow::{Context, Result};
use co_core::database::Database;
use co_jobs::{JobContext, Queue, Worker};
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

    co_integrations::discord::install_crypto_provider();

    let config = Config::from_env()?;
    let db = Database::connect(&config.database)
        .with_context(|| format!("opening database {}", config.database.url))?;
    let jobs_db = Database::connect(&config.jobs.database)
        .with_context(|| format!("opening jobs database {}", config.jobs.database.url))?;
    co_jobs::migrate(&jobs_db)?;
    let queue = Queue::new(jobs_db);
    let assets = co_web::Assets::load(&config.web.assets)?;
    let discord = config
        .discord
        .as_ref()
        .map(co_integrations::discord::rest_client);
    let integrations = co_integrations::Integrations::new(config.integrations);
    tracing::info!(
        database = %config.database.url,
        jobs_database = %config.jobs.database.url,
        assets = ?config.web.assets,
        integrations = ?integrations.enabled(),
        "starting co-bot"
    );

    let mut supervisor = Supervisor::new();

    let state = co_web::AppState::new(db.clone(), assets);
    supervisor.spawn(
        "web",
        co_web::serve(config.web, state, supervisor.shutdown_token()),
    );

    let job_context = JobContext {
        db: db.clone(),
        queue: queue.clone(),
        discord: discord.clone(),
        integrations,
    };
    supervisor.spawn(
        "jobs",
        Worker::new(co_jobs::registry(), job_context, config.jobs.worker)
            .run(supervisor.shutdown_token()),
    );
    supervisor.spawn(
        "scheduler",
        co_jobs::schedule().run(queue.clone(), supervisor.shutdown_token()),
    );

    match (config.discord, discord) {
        (Some(discord), Some(http)) => supervisor.spawn(
            "discord",
            co_discord::run(
                discord.token,
                co_discord::Bot::new(http, db, queue),
                supervisor.shutdown_token(),
            ),
        ),
        _ => tracing::warn!(
            "DISCORD_BOT_TOKEN is not set: the gateway is off, and jobs that call Discord will fail"
        ),
    }

    supervisor.run().await
}
