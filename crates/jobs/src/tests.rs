//! The queue, worker and scheduler against a real, migrated SQLite file.
//!
//! Test jobs leave evidence in an `evidence` table created in the same
//! temporary database, so each test sees only its own runs.

use std::time::Duration;

use chrono::{TimeDelta, Utc};
use co_core::database::{Database, DatabaseConfig};
use diesel::prelude::*;
use diesel::sql_types::{BigInt, Text};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::*;

struct Harness {
    ctx: JobContext,
    _dir: tempfile::TempDir,
}

fn harness() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let url = dir
        .path()
        .join("jobs.sqlite3")
        .to_string_lossy()
        .into_owned();
    let db = Database::connect(&DatabaseConfig { url, pool_size: 2 }).unwrap();
    migrate(&db).unwrap();
    diesel::sql_query("CREATE TABLE evidence (tag TEXT NOT NULL)")
        .execute(&mut db.connection().unwrap())
        .unwrap();
    Harness {
        ctx: JobContext {
            queue: Queue::new(db.clone()),
            db,
            discord: None,
            integrations: co_integrations::Integrations::new(Default::default()),
        },
        _dir: dir,
    }
}

impl Harness {
    fn queue(&self) -> &Queue {
        &self.ctx.queue
    }

    async fn record(&self, id: JobId) -> JobRecord {
        self.queue().get(id).await.unwrap().unwrap()
    }

    async fn sql(&self, query: &'static str) {
        self.ctx
            .db
            .run(move |conn| diesel::sql_query(query).execute(conn))
            .await
            .unwrap();
    }

    /// Run a worker until `done` holds for job `id`, then shut it down.
    async fn work_until(&self, id: JobId, done: impl Fn(&JobRecord) -> bool) -> JobRecord {
        self.work_until_with(id, test_config(), done).await
    }

    async fn work_until_with(
        &self,
        id: JobId,
        config: WorkerConfig,
        done: impl Fn(&JobRecord) -> bool,
    ) -> JobRecord {
        let shutdown = CancellationToken::new();
        let worker = tokio::spawn(
            Worker::new(test_registry(), self.ctx.clone(), config).run(shutdown.clone()),
        );
        let record = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let record = self.record(id).await;
                if done(&record) {
                    return record;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("job never reached the expected state");
        shutdown.cancel();
        worker.await.unwrap().unwrap();
        record
    }
}

fn test_config() -> WorkerConfig {
    WorkerConfig {
        concurrency: 2,
        max_idle: Duration::from_millis(100),
        drain_timeout: Duration::from_secs(2),
    }
}

fn test_registry() -> Registry {
    registry()
        .register::<Note>()
        .register::<FailsOnce>()
        .register::<Refuses>()
        .register::<Panics>()
        .register::<Sleeps>()
        .register::<SleepsThenNotes>()
        .register::<Slow>()
}

fn finished(record: &JobRecord) -> bool {
    matches!(record.status, JobStatus::Succeeded | JobStatus::Failed)
}

#[derive(QueryableByName)]
struct Count {
    #[diesel(sql_type = BigInt)]
    n: i64,
}

async fn evidence(ctx: &JobContext, tag: &str) -> i64 {
    let tag = tag.to_owned();
    ctx.db
        .run(move |conn| {
            diesel::sql_query("SELECT count(*) AS n FROM evidence WHERE tag = ?")
                .bind::<Text, _>(tag)
                .get_result::<Count>(conn)
                .map(|c| c.n)
        })
        .await
        .unwrap()
}

async fn leave_evidence(ctx: &JobContext, tag: String) -> Result<(), JobError> {
    ctx.db
        .run(move |conn| {
            diesel::sql_query("INSERT INTO evidence (tag) VALUES (?)")
                .bind::<Text, _>(tag)
                .execute(conn)
        })
        .await?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Note {
    tag: String,
}

impl Job for Note {
    const KIND: &'static str = "test.note";

    async fn perform(self, ctx: JobContext) -> Result<(), JobError> {
        leave_evidence(&ctx, self.tag).await
    }
}

#[derive(Serialize, Deserialize)]
struct FailsOnce {
    tag: String,
}

impl Job for FailsOnce {
    const KIND: &'static str = "test.fails_once";

    async fn perform(self, ctx: JobContext) -> Result<(), JobError> {
        let first = evidence(&ctx, &self.tag).await == 0;
        leave_evidence(&ctx, self.tag).await?;
        if first {
            Err(anyhow::anyhow!("Discord said 503"))?;
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Refuses;

impl Job for Refuses {
    const KIND: &'static str = "test.refuses";

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        Err(JobError::fail(anyhow::anyhow!("that team was deleted")))
    }
}

#[derive(Serialize, Deserialize)]
struct Panics;

impl Job for Panics {
    const KIND: &'static str = "test.panics";

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        panic!("index out of bounds")
    }
}

#[derive(Serialize, Deserialize)]
struct Sleeps {
    millis: u64,
}

impl Job for Sleeps {
    const KIND: &'static str = "test.sleeps";

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        tokio::time::sleep(Duration::from_millis(self.millis)).await;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct SleepsThenNotes {
    millis: u64,
    tag: String,
}

impl Job for SleepsThenNotes {
    const KIND: &'static str = "test.sleeps_then_notes";

    async fn perform(self, ctx: JobContext) -> Result<(), JobError> {
        tokio::time::sleep(Duration::from_millis(self.millis)).await;
        leave_evidence(&ctx, self.tag).await
    }
}

#[derive(Serialize, Deserialize)]
struct Slow;

impl Job for Slow {
    const KIND: &'static str = "test.slow";
    const TIMEOUT: Duration = Duration::from_millis(50);

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        tokio::time::sleep(Duration::from_secs(10)).await;
        Ok(())
    }
}

// --- running jobs ---------------------------------------------------------

#[tokio::test]
async fn an_enqueued_job_runs_once_and_is_marked_succeeded() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(Note {
            tag: "hello".into(),
        })
        .await
        .unwrap();

    let record = h.work_until(id, finished).await;

    assert_eq!(record.status, JobStatus::Succeeded);
    assert_eq!(record.attempts, 1);
    assert!(record.finished_at.is_some());
    assert_eq!(evidence(&h.ctx, "hello").await, 1);
}

#[tokio::test]
async fn a_scheduled_job_waits_for_its_time() {
    let h = harness();
    let soon = Utc::now() + TimeDelta::milliseconds(300);
    let later = Utc::now() + TimeDelta::hours(1);
    let soon_id = h
        .queue()
        .schedule(Note { tag: "soon".into() }, soon)
        .await
        .unwrap();
    let later_id = h
        .queue()
        .schedule(
            Note {
                tag: "later".into(),
            },
            later,
        )
        .await
        .unwrap();

    let record = h.work_until(soon_id, finished).await;

    assert!(record.started_at.unwrap() >= soon.naive_utc(), "ran early");
    assert_eq!(h.record(later_id).await.status, JobStatus::Pending);
    assert_eq!(evidence(&h.ctx, "later").await, 0);
}

#[tokio::test]
async fn a_failure_is_retried_later_with_the_error_kept() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(FailsOnce {
            tag: "flaky".into(),
        })
        .await
        .unwrap();

    let record = h.work_until(id, |r| r.last_error.is_some()).await;

    assert_eq!(record.status, JobStatus::Pending);
    assert_eq!(record.attempts, 1);
    assert_eq!(record.last_error.as_deref(), Some("Discord said 503"));
    let delay = record.run_at - record.started_at.unwrap();
    assert!(
        (TimeDelta::seconds(4)..=TimeDelta::seconds(6)).contains(&delay),
        "first retry ~5s later, got {delay}"
    );

    // Pretend the backoff has passed: the second attempt succeeds.
    h.sql("UPDATE jobs SET run_at = '2000-01-01 00:00:00'")
        .await;
    let record = h.work_until(id, finished).await;
    assert_eq!(record.status, JobStatus::Succeeded);
    assert_eq!(record.attempts, 2);
    assert_eq!(evidence(&h.ctx, "flaky").await, 2);
}

#[tokio::test]
async fn a_permanent_failure_is_not_retried() {
    let h = harness();
    let id = h.queue().enqueue(Refuses).await.unwrap();

    let record = h.work_until(id, finished).await;

    assert_eq!(record.status, JobStatus::Failed);
    assert_eq!(record.attempts, 1);
    assert_eq!(record.last_error.as_deref(), Some("that team was deleted"));
}

#[tokio::test]
async fn retries_stop_at_max_attempts() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(FailsOnce { tag: "x".into() })
        .await
        .unwrap();
    // As if this were already the last allowed attempt.
    h.sql("UPDATE jobs SET attempts = 4").await;

    let record = h.work_until(id, finished).await;

    assert_eq!(record.status, JobStatus::Failed);
    assert_eq!(record.attempts, 5);
}

#[tokio::test]
async fn a_panic_fails_the_attempt_not_the_worker() {
    let h = harness();
    let panics = h.queue().enqueue(Panics).await.unwrap();
    let after = h
        .queue()
        .enqueue(Note {
            tag: "after".into(),
        })
        .await
        .unwrap();

    let record = h.work_until(panics, |r| r.last_error.is_some()).await;
    assert!(record.last_error.unwrap().contains("panicked"));
    assert_eq!(record.status, JobStatus::Pending, "a panic is retried");

    let record = h.work_until(after, finished).await;
    assert_eq!(record.status, JobStatus::Succeeded);
}

#[tokio::test]
async fn a_job_over_its_timeout_is_abandoned_and_retried() {
    let h = harness();
    let id = h.queue().enqueue(Slow).await.unwrap();

    let record = h.work_until(id, |r| r.last_error.is_some()).await;

    assert_eq!(record.status, JobStatus::Pending);
    assert!(record.last_error.unwrap().starts_with("timed out after"));
}

#[tokio::test]
async fn an_unknown_kind_fails_instead_of_looping() {
    let h = harness();
    h.sql(
        "INSERT INTO jobs (kind, args, run_at, max_attempts, created_at)
         VALUES ('removed.in_a_deploy', 'null', '2000-01-01 00:00:00', 5, '2000-01-01 00:00:00')",
    )
    .await;

    let record = h.work_until(1, finished).await;

    assert_eq!(record.status, JobStatus::Failed);
    assert!(record.last_error.unwrap().contains("no handler"));
}

#[tokio::test]
async fn bad_arguments_fail_permanently() {
    let h = harness();
    h.sql(
        "INSERT INTO jobs (kind, args, run_at, max_attempts, created_at)
         VALUES ('test.note', '{\"wrong\": 1}', '2000-01-01 00:00:00', 5, '2000-01-01 00:00:00')",
    )
    .await;

    let record = h.work_until(1, finished).await;

    assert_eq!(record.status, JobStatus::Failed);
    assert_eq!(record.attempts, 1);
    assert!(record.last_error.unwrap().starts_with("bad job arguments"));
}

// --- restarts -------------------------------------------------------------

#[tokio::test]
async fn jobs_cut_off_by_a_crash_run_again_on_startup() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(Note {
            tag: "resumed".into(),
        })
        .await
        .unwrap();
    // The state a kill -9 mid-job leaves behind.
    h.sql("UPDATE jobs SET status = 'running', attempts = 1")
        .await;

    let record = h.work_until(id, finished).await;

    assert_eq!(record.status, JobStatus::Succeeded);
    assert_eq!(record.attempts, 2, "the interrupted run still counts");
    assert_eq!(evidence(&h.ctx, "resumed").await, 1);
}

#[tokio::test]
async fn a_crash_during_the_final_attempt_fails_the_job() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(Note {
            tag: "never".into(),
        })
        .await
        .unwrap();
    h.sql("UPDATE jobs SET status = 'running', attempts = 5")
        .await;

    let record = h.work_until(id, finished).await;

    assert_eq!(record.status, JobStatus::Failed);
    assert_eq!(evidence(&h.ctx, "never").await, 0);
}

#[tokio::test]
async fn shutdown_waits_for_running_jobs() {
    let h = harness();
    let id = h.queue().enqueue(Sleeps { millis: 200 }).await.unwrap();

    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(
        Worker::new(test_registry(), h.ctx.clone(), test_config()).run(shutdown.clone()),
    );
    while h.record(id).await.status != JobStatus::Running {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    shutdown.cancel();
    worker.await.unwrap().unwrap();

    assert_eq!(h.record(id).await.status, JobStatus::Succeeded);
}

#[tokio::test]
async fn jobs_still_running_after_the_drain_timeout_go_back_to_the_queue() {
    let h = harness();
    let id = h.queue().enqueue(Sleeps { millis: 10_000 }).await.unwrap();
    let config = WorkerConfig {
        drain_timeout: Duration::from_millis(50),
        ..test_config()
    };

    let shutdown = CancellationToken::new();
    let worker =
        tokio::spawn(Worker::new(test_registry(), h.ctx.clone(), config).run(shutdown.clone()));
    while h.record(id).await.status != JobStatus::Running {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    shutdown.cancel();
    worker.await.unwrap().unwrap();

    let record = h.record(id).await;
    assert_eq!(record.status, JobStatus::Pending);
    assert_eq!(record.attempts, 0, "a deploy doesn't use up an attempt");
}

#[tokio::test]
async fn an_abandoned_job_stops_rather_than_finishing_in_the_background() {
    let h = harness();
    let id = h
        .queue()
        .enqueue(SleepsThenNotes {
            millis: 300,
            tag: "late".into(),
        })
        .await
        .unwrap();
    let config = WorkerConfig {
        drain_timeout: Duration::from_millis(50),
        ..test_config()
    };

    let shutdown = CancellationToken::new();
    let worker =
        tokio::spawn(Worker::new(test_registry(), h.ctx.clone(), config).run(shutdown.clone()));
    while h.record(id).await.status != JobStatus::Running {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    shutdown.cancel();
    worker.await.unwrap().unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(
        evidence(&h.ctx, "late").await,
        0,
        "the handler kept running"
    );
}

// --- enqueueing -----------------------------------------------------------

#[tokio::test]
async fn a_unique_key_enqueues_once() {
    let h = harness();
    let at = Utc::now();
    let first = h
        .queue()
        .schedule_unique(Note { tag: "a".into() }, at, "digest:team-1:2026-11-30")
        .await
        .unwrap();
    let second = h
        .queue()
        .schedule_unique(Note { tag: "b".into() }, at, "digest:team-1:2026-11-30")
        .await
        .unwrap();

    assert!(first.is_some());
    assert_eq!(second, None);
}

#[tokio::test]
async fn only_pending_jobs_can_be_cancelled() {
    let h = harness();
    let id = h
        .queue()
        .schedule(Note { tag: "c".into() }, Utc::now() + TimeDelta::hours(1))
        .await
        .unwrap();

    assert!(h.queue().cancel(id).await.unwrap());
    assert!(!h.queue().cancel(id).await.unwrap(), "already cancelled");
    let record = h.record(id).await;
    assert_eq!(record.status, JobStatus::Cancelled);
    assert!(record.finished_at.is_some());
}

#[tokio::test]
async fn pruning_keeps_failed_and_recent_jobs() {
    let h = harness();
    for _ in 0..4 {
        h.queue().enqueue(Note { tag: "p".into() }).await.unwrap();
    }
    h.sql(
        "UPDATE jobs SET finished_at = '2000-01-01 00:00:00', status = CASE id
           WHEN 1 THEN 'succeeded' WHEN 2 THEN 'cancelled' WHEN 3 THEN 'failed' ELSE 'pending' END",
    )
    .await;
    let recent = h.queue().enqueue(Note { tag: "p".into() }).await.unwrap();
    h.sql("UPDATE jobs SET status = 'succeeded', finished_at = datetime('now') WHERE id = 5")
        .await;

    let pruned = h
        .queue()
        .prune(Utc::now() - TimeDelta::days(7))
        .await
        .unwrap();

    assert_eq!(pruned, 2);
    assert!(h.queue().get(1).await.unwrap().is_none());
    assert!(
        h.queue().get(3).await.unwrap().is_some(),
        "failed jobs stay"
    );
    assert!(h.queue().get(recent).await.unwrap().is_some());
}

#[test]
fn backoff_grows_then_caps_at_an_hour() {
    let secs: Vec<u64> = (1..=8).map(|n| backoff(n).as_secs()).collect();
    assert_eq!(secs, [5, 20, 80, 320, 1280, 3600, 3600, 3600]);
}

// --- scheduling -----------------------------------------------------------

#[test]
fn the_real_schedule_parses() {
    let now = "2026-11-30T12:00:30Z".parse().unwrap();
    let upcoming = schedule().upcoming(now);
    assert_eq!(
        upcoming,
        [(
            "prune_finished_jobs",
            "2026-11-30T12:12:00Z".parse().unwrap()
        )]
    );
}

#[test]
fn recurring_keys_name_the_task_and_fire_time() {
    let at = "2026-11-30T05:00:00Z".parse().unwrap();
    assert_eq!(
        recurring_key("wowaudit_roster_sync", at),
        "recurring:wowaudit_roster_sync:2026-11-30T05:00:00Z"
    );
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Tick;

impl Job for Tick {
    const KIND: &'static str = "test.tick";

    async fn perform(self, _: JobContext) -> Result<(), JobError> {
        Ok(())
    }
}

#[tokio::test]
async fn two_schedulers_enqueue_each_run_once() {
    let h = harness();
    let shutdown = CancellationToken::new();
    // Every second (croner takes an optional leading seconds field).
    let schedulers: Vec<_> = (0..2)
        .map(|_| {
            tokio::spawn(
                Schedule::new()
                    .every::<Tick>("tick", "* * * * * *")
                    .run(h.queue().clone(), shutdown.clone()),
            )
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(2100)).await;
    shutdown.cancel();
    for scheduler in schedulers {
        scheduler.await.unwrap().unwrap();
    }

    #[derive(QueryableByName)]
    struct Key {
        #[diesel(sql_type = Text)]
        unique_key: String,
    }
    let keys: Vec<String> = h
        .ctx
        .db
        .run(|conn| diesel::sql_query("SELECT unique_key FROM jobs ORDER BY id").load::<Key>(conn))
        .await
        .unwrap()
        .into_iter()
        .map(|k| k.unique_key)
        .collect();
    assert!(keys.len() >= 2, "a run per second, got {keys:?}");
    let mut unique = keys.clone();
    unique.dedup();
    assert_eq!(unique, keys, "no run enqueued twice");
    assert!(keys.iter().all(|k| k.starts_with("recurring:tick:")));
}

#[test]
fn api_errors_retry_only_when_they_might_pass() {
    use co_integrations::ApiError;
    let retry = |e| matches!(JobError::api(e), JobError::Retry(_));
    assert!(retry(ApiError::RateLimited {
        service: "Raider.io",
        retry_after: None,
    }));
    assert!(retry(ApiError::Unavailable {
        service: "Battle.net",
        detail: "HTTP 503".into(),
    }));
    assert!(!retry(ApiError::Unauthorized {
        service: "wowaudit",
        detail: "401".into(),
    }));
    assert!(!retry(ApiError::NotConfigured {
        service: "Warcraft Logs",
    }));
}
