//! Persistent background jobs: a queue in its own SQLite database, a worker
//! that runs due jobs, and a scheduler for recurring ones.
//!
//! Hand-rolled on Diesel rather than Apalis (RUST_MIGRATION.md §14): the
//! requirements are small, and owning them keeps one SQL stack, one
//! connection pool type and a table anyone can read with `sqlite3`.
//!
//! ```text
//! Queue::enqueue / schedule ──insert──▶ jobs table ◀──claim / record── Worker ──▶ Job::perform
//!                     ▲
//! Schedule (cron) ────┘  (schedule_unique, keyed per fire time)
//! ```
//!
//! Job handlers deserialise their arguments and call into `co-core`; the
//! business logic stays there (§14.2).

pub mod discord;
mod job;
pub mod maintenance;
mod queue;
mod scheduler;
mod schema;
mod worker;

pub use job::{Job, JobContext, JobError, Registry};
pub use queue::{JobId, JobRecord, JobStatus, Queue, QueueError, migrate};
pub use scheduler::{Schedule, recurring_key};
pub use worker::{Worker, WorkerConfig, backoff};

/// Every job this app runs. A kind missing here fails when a worker meets it.
pub fn registry() -> Registry {
    Registry::new()
        .register::<maintenance::PruneFinishedJobs>()
        .register::<discord::PingFollowup>()
}

/// The recurring schedule (UTC). The Rails schedule in `config/recurring.yml`
/// moves here task by task as each job is ported.
pub fn schedule() -> Schedule {
    Schedule::new().every::<maintenance::PruneFinishedJobs>("prune_finished_jobs", "12 * * * *")
}

#[cfg(test)]
mod tests;
