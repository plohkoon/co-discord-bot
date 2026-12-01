//! Recurring jobs: the Rust counterpart of `config/recurring.yml`.
//!
//! The scheduler never runs anything itself. At each fire time it enqueues an
//! ordinary job, keyed `recurring:<name>:<fire time>`, and the worker runs it
//! like any other. The key makes enqueueing idempotent, so two schedulers
//! (two processes overlapping in a deploy, or a restart within the same
//! minute) can't enqueue the same run twice.
//!
//! Like Solid Queue, it doesn't catch up: a fire time that passed while the
//! process was down is skipped, and the next one runs as normal. Schedules
//! are evaluated in UTC, which is what the Rails schedules mean in production
//! (Fugit parses `every day at 5am` in the server's zone, and Fly's is UTC).

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use chrono::{DateTime, Utc};
use croner::Cron;
use tokio_util::sync::CancellationToken;

use crate::job::Job;
use crate::queue::{JobId, Queue, QueueError};

/// The scheduler re-reads the clock at least this often, so a long sleep
/// can't drift past a fire time (a suspended laptop, a clock correction).
const MAX_SLEEP: Duration = Duration::from_secs(60);
/// Pause before retrying after the jobs database refused an enqueue.
const RETRY_AFTER: Duration = Duration::from_secs(5);

type Enqueue =
    fn(Queue, DateTime<Utc>, String) -> Pin<Box<dyn Future<Output = EnqueueResult> + Send>>;
type EnqueueResult = Result<Option<JobId>, QueueError>;

struct Task {
    name: &'static str,
    cron: Cron,
    enqueue: Enqueue,
}

impl Task {
    fn next_after(&self, after: DateTime<Utc>) -> DateTime<Utc> {
        self.cron
            .find_next_occurrence(&after, false)
            .unwrap_or_else(|e| panic!("schedule {:?} has no next run: {e}", self.name))
    }
}

#[derive(Default)]
pub struct Schedule {
    tasks: Vec<Task>,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueue `J::default()` whenever `cron` (five fields, UTC) fires.
    ///
    /// # Panics
    /// On an invalid cron expression or a duplicate name: the schedule is
    /// fixed at compile time, so these are startup bugs, and a test builds the
    /// real schedule to catch them.
    pub fn every<J: Job + Default>(mut self, name: &'static str, cron: &str) -> Self {
        let cron: Cron = cron
            .parse()
            .unwrap_or_else(|e| panic!("schedule {name:?}: invalid cron {cron:?}: {e}"));
        assert!(
            self.tasks.iter().all(|t| t.name != name),
            "schedule {name:?} defined twice"
        );
        self.tasks.push(Task {
            name,
            cron,
            enqueue: |queue, at, key| {
                Box::pin(async move { queue.schedule_unique(J::default(), at, key).await })
            },
        });
        self
    }

    /// Each task's next fire time after `now`, soonest first.
    pub fn upcoming(&self, now: DateTime<Utc>) -> Vec<(&'static str, DateTime<Utc>)> {
        let mut upcoming: Vec<_> = self
            .tasks
            .iter()
            .map(|t| (t.name, t.next_after(now)))
            .collect();
        upcoming.sort_by_key(|&(_, at)| at);
        upcoming
    }

    pub async fn run(self, queue: Queue, shutdown: CancellationToken) -> anyhow::Result<()> {
        let now = Utc::now();
        let mut next: Vec<DateTime<Utc>> = self.tasks.iter().map(|t| t.next_after(now)).collect();
        for (name, at) in self.upcoming(now) {
            tracing::info!(task = name, next_run = %at, "recurring job scheduled");
        }

        loop {
            let now = Utc::now();
            let mut failed = false;
            for (task, at) in self.tasks.iter().zip(next.iter_mut()) {
                if *at > now {
                    continue;
                }
                let key = recurring_key(task.name, *at);
                match (task.enqueue)(queue.clone(), *at, key).await {
                    Ok(Some(id)) => {
                        tracing::info!(task = task.name, job = id, "enqueued recurring job")
                    }
                    Ok(None) => {
                        tracing::debug!(task = task.name, "already enqueued by another scheduler")
                    }
                    Err(error) => {
                        // Leave `at` alone so the next pass tries this run again.
                        tracing::error!(task = task.name, %error, "could not enqueue recurring job");
                        failed = true;
                        continue;
                    }
                }
                // From `now`, not `at`: after a long stall (a suspended
                // laptop), runs missed in between are skipped, not replayed.
                *at = task.next_after(now);
            }

            let sleep = if failed {
                RETRY_AFTER
            } else {
                next.iter()
                    .min()
                    .map_or(MAX_SLEEP, |at| {
                        (*at - Utc::now()).to_std().unwrap_or(Duration::ZERO)
                    })
                    .min(MAX_SLEEP)
            };
            tokio::select! {
                () = shutdown.cancelled() => return Ok(()),
                () = tokio::time::sleep(sleep) => {}
            }
        }
    }
}

/// `recurring:prune_finished_jobs:2026-11-30T12:00:00Z`
pub fn recurring_key(name: &str, at: DateTime<Utc>) -> String {
    format!(
        "recurring:{name}:{}",
        at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    )
}
