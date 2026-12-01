//! The jobs table and the handle everything uses to enqueue work.
//!
//! Each state change is one short write, so a worker never holds the jobs
//! database while a job runs. The row's `status` is the whole state machine:
//!
//! ```text
//! pending ──claim──▶ running ──ok──▶ succeeded
//!    ▲                  │
//!    └──retry/release───┤
//!                       └──fail / out of attempts──▶ failed
//! pending ──cancel──▶ cancelled
//! ```

use std::sync::Arc;

use chrono::{DateTime, NaiveDateTime, Utc};
use co_core::database::{Database, DbError};
use diesel::deserialize::{self, FromSql, FromSqlRow};
use diesel::expression::AsExpression;
use diesel::prelude::*;
use diesel::serialize::{self, IsNull, Output, ToSql};
use diesel::sql_types::Text;
use diesel::sqlite::{Sqlite, SqliteValue};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use tokio::sync::Notify;

use crate::job::Job;
use crate::schema::jobs;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub type JobId = i64;

#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error(transparent)]
    Database(#[from] DbError),
    #[error("could not serialise job arguments: {0}")]
    Serialize(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromSqlRow, AsExpression)]
#[diesel(sql_type = Text)]
pub enum JobStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

impl ToSql<Text, Sqlite> for JobStatus {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.as_str());
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Sqlite> for JobStatus {
    fn from_sql(bytes: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        let text = <String as FromSql<Text, Sqlite>>::from_sql(bytes)?;
        Ok(match text.as_str() {
            "pending" => Self::Pending,
            "running" => Self::Running,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            other => return Err(format!("unknown job status {other:?}").into()),
        })
    }
}

/// A row of the jobs table, for inspection (tests, an admin page).
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = jobs, check_for_backend(Sqlite))]
pub struct JobRecord {
    pub id: JobId,
    pub kind: String,
    pub args: String,
    pub status: JobStatus,
    pub run_at: NaiveDateTime,
    pub attempts: i32,
    pub max_attempts: i32,
    pub unique_key: Option<String>,
    pub last_error: Option<String>,
    pub created_at: NaiveDateTime,
    pub started_at: Option<NaiveDateTime>,
    pub finished_at: Option<NaiveDateTime>,
}

/// A job a worker has claimed and must now run.
#[derive(Debug, Queryable)]
pub(crate) struct Claimed {
    pub id: JobId,
    pub kind: String,
    pub args: String,
    pub attempts: i32,
    pub max_attempts: i32,
}

/// Open the jobs database and bring its schema up to date. Synchronous: call
/// it at startup, before anything enqueues.
pub fn migrate(db: &Database) -> anyhow::Result<()> {
    let mut conn = db.connection()?;
    let applied = conn
        .run_pending_migrations(MIGRATIONS)
        .map_err(|e| anyhow::anyhow!("migrating the jobs database: {e}"))?;
    for version in applied {
        tracing::info!(%version, "applied jobs migration");
    }
    Ok(())
}

/// Enqueue and manage jobs. Cheap to clone; every clone shares one wake-up
/// signal, so the worker starts a newly enqueued job straight away instead of
/// at its next poll.
#[derive(Clone)]
pub struct Queue {
    db: Database,
    wake: Arc<Notify>,
}

impl Queue {
    /// `db` must already be migrated (see [`migrate`]).
    pub fn new(db: Database) -> Self {
        Self {
            db,
            wake: Arc::new(Notify::new()),
        }
    }

    /// Run `job` as soon as a worker is free.
    pub async fn enqueue<J: Job>(&self, job: J) -> Result<JobId, QueueError> {
        let id = self.insert(row(&job)?, Utc::now(), None).await?;
        Ok(id.expect("an insert without a unique key always succeeds"))
    }

    /// Run `job` no earlier than `run_at`. Survives restarts: the row is the
    /// timer.
    pub async fn schedule<J: Job>(
        &self,
        job: J,
        run_at: DateTime<Utc>,
    ) -> Result<JobId, QueueError> {
        let id = self.insert(row(&job)?, run_at, None).await?;
        Ok(id.expect("an insert without a unique key always succeeds"))
    }

    /// Like [`schedule`](Self::schedule), unless a job with `key` already
    /// exists, in which case nothing is enqueued and this returns `None`.
    pub async fn schedule_unique<J: Job>(
        &self,
        job: J,
        run_at: DateTime<Utc>,
        key: impl Into<String>,
    ) -> Result<Option<JobId>, QueueError> {
        self.insert(row(&job)?, run_at, Some(key.into())).await
    }

    async fn insert(
        &self,
        (kind, args, max_attempts): Row,
        run_at: DateTime<Utc>,
        key: Option<String>,
    ) -> Result<Option<JobId>, QueueError> {
        let now = now();
        let id = self
            .db
            .run(move |conn| {
                diesel::insert_into(jobs::table)
                    .values((
                        jobs::kind.eq(kind),
                        jobs::args.eq(args),
                        jobs::status.eq(JobStatus::Pending),
                        jobs::run_at.eq(run_at.naive_utc()),
                        jobs::max_attempts.eq(max_attempts),
                        jobs::unique_key.eq(key),
                        jobs::created_at.eq(now),
                    ))
                    .on_conflict_do_nothing()
                    .returning(jobs::id)
                    .get_result(conn)
                    .optional()
            })
            .await?;
        if id.is_some() {
            self.wake.notify_one();
        }
        Ok(id)
    }

    /// Cancel a job that hasn't started. Returns whether it was pending.
    pub async fn cancel(&self, id: JobId) -> Result<bool, QueueError> {
        let now = now();
        let changed = self
            .db
            .run(move |conn| {
                diesel::update(
                    jobs::table
                        .find(id)
                        .filter(jobs::status.eq(JobStatus::Pending)),
                )
                .set((
                    jobs::status.eq(JobStatus::Cancelled),
                    jobs::finished_at.eq(now),
                ))
                .execute(conn)
            })
            .await?;
        Ok(changed == 1)
    }

    pub async fn get(&self, id: JobId) -> Result<Option<JobRecord>, QueueError> {
        Ok(self
            .db
            .run(move |conn| {
                jobs::table
                    .find(id)
                    .select(JobRecord::as_select())
                    .first(conn)
                    .optional()
            })
            .await?)
    }

    /// Delete succeeded and cancelled jobs that finished before `before`.
    /// Failed jobs stay until someone looks at them.
    pub async fn prune(&self, before: DateTime<Utc>) -> Result<usize, QueueError> {
        let before = before.naive_utc();
        Ok(self
            .db
            .run(move |conn| {
                diesel::delete(
                    jobs::table
                        .filter(jobs::status.eq_any([JobStatus::Succeeded, JobStatus::Cancelled]))
                        .filter(jobs::finished_at.lt(before)),
                )
                .execute(conn)
            })
            .await?)
    }

    // --- worker side ------------------------------------------------------

    pub(crate) async fn notified(&self) {
        self.wake.notified().await;
    }

    /// Take the next due job, marking it running. An IMMEDIATE transaction
    /// takes SQLite's write lock up front, so two workers (say, two processes
    /// overlapping during a deploy) can never claim the same row.
    pub(crate) async fn claim(&self) -> Result<Option<Claimed>, DbError> {
        let now = now();
        self.db
            .run(move |conn| {
                conn.immediate_transaction(|conn| {
                    let Some(id) = jobs::table
                        .filter(jobs::status.eq(JobStatus::Pending))
                        .filter(jobs::run_at.le(now))
                        .order((jobs::run_at, jobs::id))
                        .select(jobs::id)
                        .first::<JobId>(conn)
                        .optional()?
                    else {
                        return Ok(None);
                    };
                    diesel::update(jobs::table.find(id))
                        .set((
                            jobs::status.eq(JobStatus::Running),
                            jobs::attempts.eq(jobs::attempts + 1),
                            jobs::started_at.eq(now),
                        ))
                        .returning((
                            jobs::id,
                            jobs::kind,
                            jobs::args,
                            jobs::attempts,
                            jobs::max_attempts,
                        ))
                        .get_result(conn)
                        .map(Some)
                })
            })
            .await
    }

    /// When the earliest pending job is due, if there is one.
    pub(crate) async fn next_run_at(&self) -> Result<Option<DateTime<Utc>>, DbError> {
        let at = self
            .db
            .run(|conn| {
                jobs::table
                    .filter(jobs::status.eq(JobStatus::Pending))
                    .select(diesel::dsl::min(jobs::run_at))
                    .first::<Option<NaiveDateTime>>(conn)
            })
            .await?;
        Ok(at.map(|at| at.and_utc()))
    }

    pub(crate) async fn succeed(&self, id: JobId) -> Result<(), DbError> {
        let now = now();
        self.db
            .run(move |conn| {
                diesel::update(jobs::table.find(id))
                    .set((
                        jobs::status.eq(JobStatus::Succeeded),
                        jobs::finished_at.eq(now),
                    ))
                    .execute(conn)
            })
            .await?;
        Ok(())
    }

    pub(crate) async fn retry(
        &self,
        id: JobId,
        run_at: DateTime<Utc>,
        error: String,
    ) -> Result<(), DbError> {
        self.db
            .run(move |conn| {
                diesel::update(jobs::table.find(id))
                    .set((
                        jobs::status.eq(JobStatus::Pending),
                        jobs::run_at.eq(run_at.naive_utc()),
                        jobs::last_error.eq(error),
                    ))
                    .execute(conn)
            })
            .await?;
        Ok(())
    }

    pub(crate) async fn fail(&self, id: JobId, error: String) -> Result<(), DbError> {
        let now = now();
        self.db
            .run(move |conn| {
                diesel::update(jobs::table.find(id))
                    .set((
                        jobs::status.eq(JobStatus::Failed),
                        jobs::finished_at.eq(now),
                        jobs::last_error.eq(error),
                    ))
                    .execute(conn)
            })
            .await?;
        Ok(())
    }

    /// Put every running job back to pending. Only safe while this process is
    /// the sole worker on this database, which is how it's deployed: at
    /// startup (anything still running was cut off by a crash or kill) and at
    /// shutdown (anything still running was just aborted).
    ///
    /// `refund_attempt` decides whether the interrupted run counts. At
    /// shutdown it doesn't: a deploy isn't the job's fault. After a crash it
    /// does, so a job that crashes the process every time still runs out of
    /// attempts instead of crash-looping it forever.
    pub(crate) async fn release_running(&self, refund_attempt: bool) -> Result<usize, DbError> {
        self.db
            .run(move |conn| {
                let running = jobs::table.filter(jobs::status.eq(JobStatus::Running));
                let release = diesel::update(running);
                if refund_attempt {
                    release
                        .set((
                            jobs::status.eq(JobStatus::Pending),
                            jobs::attempts.eq(jobs::attempts - 1),
                            jobs::started_at.eq(None::<NaiveDateTime>),
                        ))
                        .execute(conn)
                } else {
                    release
                        .set(jobs::status.eq(JobStatus::Pending))
                        .execute(conn)
                }
            })
            .await
    }
}

/// What a job contributes to its row. Serialised before any `.await`, so a
/// job type needn't be `Sync` to be enqueued.
type Row = (&'static str, String, i32);

fn row<J: Job>(job: &J) -> Result<Row, serde_json::Error> {
    Ok((J::KIND, serde_json::to_string(job)?, J::MAX_ATTEMPTS as i32))
}

fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}
