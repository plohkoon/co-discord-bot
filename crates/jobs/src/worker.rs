//! Runs jobs: claims due rows, runs up to `concurrency` at once, and records
//! each outcome.
//!
//! Idle cost is near zero. Instead of polling on a fixed interval, the worker
//! sleeps until the earliest pending job is due, or until an enqueue in this
//! process wakes it. `max_idle` caps the sleep as a backstop.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use crate::job::{JobContext, JobError, Registry};
use crate::queue::{Claimed, Queue};

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    /// Jobs running at once. Most jobs wait on Discord or the database, so a
    /// handful is plenty; SQLite has one writer anyway.
    pub concurrency: usize,
    /// Longest the worker sleeps before checking for due jobs again.
    pub max_idle: Duration,
    /// How long in-flight jobs get to finish at shutdown before they're
    /// aborted and returned to the queue. Keep it under the supervisor's grace
    /// period, or the supervisor aborts the worker before it can tidy up.
    pub drain_timeout: Duration,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            concurrency: 4,
            max_idle: Duration::from_secs(60),
            drain_timeout: Duration::from_secs(8),
        }
    }
}

pub struct Worker {
    queue: Queue,
    registry: Arc<Registry>,
    context: JobContext,
    config: WorkerConfig,
}

impl Worker {
    pub fn new(registry: Registry, context: JobContext, config: WorkerConfig) -> Self {
        assert!(
            config.concurrency > 0,
            "worker concurrency must be at least 1"
        );
        Self {
            queue: context.queue.clone(),
            registry: Arc::new(registry),
            context,
            config,
        }
    }

    /// Run until `shutdown` is cancelled, then let in-flight jobs finish.
    pub async fn run(self, shutdown: CancellationToken) -> anyhow::Result<()> {
        let recovered = self.queue.release_running(false).await?;
        if recovered > 0 {
            tracing::warn!(
                count = recovered,
                "re-queued jobs interrupted by the last shutdown"
            );
        }
        tracing::info!(concurrency = self.config.concurrency, "job worker started");

        let slots = Arc::new(Semaphore::new(self.config.concurrency));
        let mut running = JoinSet::new();
        loop {
            // Drop finished tasks' results; outcomes are recorded by the tasks.
            while running.try_join_next().is_some() {}

            let permit = tokio::select! {
                () = shutdown.cancelled() => break,
                permit = slots.clone().acquire_owned() => permit.expect("semaphore is never closed"),
            };
            let Some(job) = self.next_job(&shutdown).await else {
                break;
            };
            running.spawn(execute(
                job,
                permit,
                self.registry.clone(),
                self.context.clone(),
            ));
        }

        self.drain(running).await
    }

    /// Wait for a due job, or `None` at shutdown.
    async fn next_job(&self, shutdown: &CancellationToken) -> Option<Claimed> {
        loop {
            match self.queue.claim().await {
                Ok(Some(job)) => return Some(job),
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "could not claim a job"),
            }
            let idle = match self.queue.next_run_at().await {
                Ok(Some(at)) => (at - Utc::now())
                    .to_std()
                    .unwrap_or(Duration::ZERO)
                    .min(self.config.max_idle),
                Ok(None) => self.config.max_idle,
                Err(error) => {
                    tracing::error!(%error, "could not read the queue");
                    self.config.max_idle
                }
            };
            tokio::select! {
                () = shutdown.cancelled() => return None,
                () = self.queue.notified() => {}
                () = tokio::time::sleep(idle) => {}
            }
        }
    }

    async fn drain(&self, mut running: JoinSet<()>) -> anyhow::Result<()> {
        if running.is_empty() {
            return Ok(());
        }
        tracing::info!(count = running.len(), "waiting for running jobs");
        let finished = tokio::time::timeout(self.config.drain_timeout, async {
            while running.join_next().await.is_some() {}
        })
        .await;
        if finished.is_err() {
            running.shutdown().await;
            let released = self.queue.release_running(true).await?;
            tracing::warn!(
                count = released,
                "jobs still running at shutdown were stopped and re-queued"
            );
        }
        Ok(())
    }
}

/// Run one claimed job and record what happened. Holds its concurrency slot
/// until the outcome is written.
async fn execute(
    job: Claimed,
    _permit: OwnedSemaphorePermit,
    registry: Arc<Registry>,
    context: JobContext,
) {
    let span = tracing::info_span!("job", id = job.id, kind = %job.kind, attempt = job.attempts);
    let queue = context.queue.clone();
    let started = Instant::now();

    let outcome = if job.attempts > job.max_attempts {
        // Only reachable when a crash interrupted the final attempt.
        Err(JobError::fail(anyhow::anyhow!(
            "the process stopped during the final attempt"
        )))
    } else if let Some(handler) = registry.get(&job.kind) {
        // A task of its own, so a panic fails this job rather than the worker.
        // Aborted with this one (at shutdown) rather than left running
        // detached after its row has gone back to the queue.
        let mut task = AbortOnDrop(tokio::spawn(
            (handler.run)(context, job.args).instrument(span.clone()),
        ));
        match tokio::time::timeout(handler.timeout, &mut task.0).await {
            Ok(Ok(result)) => result,
            Ok(Err(join_error)) => Err(JobError::Retry(anyhow::anyhow!("panicked: {join_error}"))),
            Err(_) => Err(JobError::Retry(anyhow::anyhow!(
                "timed out after {:?}",
                handler.timeout
            ))),
        }
    } else {
        Err(JobError::fail(anyhow::anyhow!(
            "no handler is registered for this kind"
        )))
    };

    let elapsed = started.elapsed();
    let recorded = async {
        match outcome {
            Ok(()) => {
                tracing::info!(?elapsed, "job succeeded");
                queue.succeed(job.id).await
            }
            Err(JobError::Retry(error)) if job.attempts < job.max_attempts => {
                let delay = backoff(job.attempts as u32);
                let error = format!("{error:#}");
                tracing::warn!(?elapsed, error, retry_in = ?delay, "job failed; will retry");
                queue.retry(job.id, Utc::now() + delay, error).await
            }
            Err(JobError::Retry(error) | JobError::Fail(error)) => {
                let error = format!("{error:#}");
                tracing::error!(?elapsed, error, "job failed");
                queue.fail(job.id, error).await
            }
        }
    }
    .instrument(span.clone())
    .await;
    if let Err(error) = recorded {
        // The row stays `running`; the next startup re-queues it.
        span.in_scope(|| tracing::error!(%error, "could not record the job's outcome"));
    }
}

struct AbortOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Wait before retry number `attempt` (1 = after the first failure): 5s, 20s,
/// 80s, ~5m, ~21m, then an hour at most.
pub fn backoff(attempt: u32) -> Duration {
    let exponent = attempt.saturating_sub(1).min(5);
    Duration::from_secs(5 * 4u64.pow(exponent)).min(Duration::from_secs(3600))
}
