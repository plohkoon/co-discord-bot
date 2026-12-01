//! Keeping the jobs table small.

use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use crate::job::{Job, JobContext, JobError};

/// How long succeeded and cancelled jobs stay visible. Solid Queue keeps them
/// a day; a week leaves room to look back at what ran over a weekend.
pub const RETENTION: TimeDelta = TimeDelta::days(7);

/// Deletes finished jobs past [`RETENTION`]. The Solid Queue equivalent is
/// production's hourly `clear_solid_queue_finished_jobs` task.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PruneFinishedJobs;

impl Job for PruneFinishedJobs {
    const KIND: &'static str = "jobs.prune_finished";

    async fn perform(self, ctx: JobContext) -> Result<(), JobError> {
        let pruned = ctx.queue.prune(Utc::now() - RETENTION).await?;
        tracing::info!(pruned, "pruned finished jobs");
        Ok(())
    }
}
