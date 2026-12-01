//! What a job is: a serialisable value with a handler, and the registry that
//! maps the `kind` stored in each row back to that handler.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use co_core::database::Database;
use co_integrations::discord::Client as DiscordClient;
use co_integrations::{ApiError, Integrations};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::queue::Queue;

/// A unit of background work. The value itself is the job's arguments: it is
/// stored as JSON when enqueued and deserialised again when a worker runs it,
/// possibly in a later process after a restart.
///
/// Jobs run at least once, not exactly once: a crash between finishing the
/// work and recording it means the job runs again. Make `perform` safe to
/// repeat, by checking recorded state (a stored message id, a status column)
/// before any side effect (RUST_MIGRATION.md §14.5).
pub trait Job: Serialize + DeserializeOwned + Send + 'static {
    /// Stored in the row and used to find the handler. Never rename one that
    /// may have rows waiting: those would fail as unknown kinds.
    const KIND: &'static str;
    /// Total runs allowed, including the first, before the job is marked failed.
    const MAX_ATTEMPTS: u32 = 5;
    /// A run that takes longer is abandoned and counts as a failed attempt.
    const TIMEOUT: Duration = Duration::from_secs(300);

    fn perform(self, ctx: JobContext) -> impl Future<Output = Result<(), JobError>> + Send;
}

/// What a job can reach. Cheap to clone: everything inside is a handle.
#[derive(Clone)]
pub struct JobContext {
    pub db: Database,
    pub queue: Queue,
    /// `None` when no bot token is configured.
    pub discord: Option<Arc<DiscordClient>>,
    /// Battle.net, Raider.io, Warcraft Logs, wowaudit.
    pub integrations: Integrations,
}

impl JobContext {
    /// The Discord REST client, or a permanent failure when there isn't one:
    /// retrying won't make a token appear.
    pub fn discord(&self) -> Result<&DiscordClient, JobError> {
        self.discord
            .as_deref()
            .ok_or_else(|| JobError::fail(anyhow::anyhow!("Discord is not configured")))
    }
}

/// Why a run failed, which decides what happens next.
#[derive(Debug)]
pub enum JobError {
    /// Possibly transient (a timeout, a 5xx, a locked database): try again
    /// later, until attempts run out. What `?` produces for any error.
    Retry(anyhow::Error),
    /// Retrying can't help (bad arguments, a 404 for something deleted): mark
    /// the job failed now.
    Fail(anyhow::Error),
}

impl JobError {
    pub fn fail(error: impl Into<anyhow::Error>) -> Self {
        Self::Fail(error.into())
    }

    /// Retry what might pass later (a rate limit, an outage); fail the rest
    /// (refused credentials, a malformed request, a service not configured).
    /// Handle `ApiError::NotFound` before this where "not found" is an answer
    /// rather than a failure. Use as `.map_err(JobError::api)?`.
    pub fn api(error: ApiError) -> Self {
        if error.is_transient() {
            Self::Retry(error.into())
        } else {
            Self::Fail(error.into())
        }
    }
}

// The same trick anyhow uses: `JobError` doesn't implement `std::error::Error`,
// so this blanket impl can't overlap with `From<JobError> for JobError`.
impl<E: Into<anyhow::Error>> From<E> for JobError {
    fn from(error: E) -> Self {
        Self::Retry(error.into())
    }
}

pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type Run = dyn Fn(JobContext, String) -> BoxFuture<Result<(), JobError>> + Send + Sync;

pub(crate) struct Handler {
    pub run: Arc<Run>,
    pub timeout: Duration,
}

/// Every job kind this process can run. Built once at startup.
#[derive(Default)]
pub struct Registry {
    handlers: HashMap<&'static str, Handler>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// # Panics
    /// If two job types share a `KIND`: a startup bug, not a runtime condition.
    pub fn register<J: Job>(mut self) -> Self {
        let run: Arc<Run> = Arc::new(|ctx, args| {
            Box::pin(async move {
                let job: J = serde_json::from_str(&args).map_err(|e| {
                    JobError::fail(anyhow::Error::new(e).context("bad job arguments"))
                })?;
                job.perform(ctx).await
            })
        });
        let previous = self.handlers.insert(
            J::KIND,
            Handler {
                run,
                timeout: J::TIMEOUT,
            },
        );
        assert!(
            previous.is_none(),
            "job kind {:?} registered twice",
            J::KIND
        );
        self
    }

    pub(crate) fn get(&self, kind: &str) -> Option<&Handler> {
        self.handlers.get(kind)
    }
}
