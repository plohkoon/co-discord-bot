//! `/ping`: a smoke test through every subsystem. The reply proves the
//! gateway received the interaction and REST can answer it; the follow-up,
//! sent a few seconds later by a queued job, proves the job queue, the
//! worker and REST-from-a-job all work.

use std::time::Duration;

use chrono::{TimeDelta, Utc};
use co_jobs::discord::PingFollowup;
use twilight_model::application::command::{Command, CommandType};
use twilight_model::application::interaction::Interaction;
use twilight_util::builder::command::CommandBuilder;

use super::reply_ephemeral;
use crate::bot::Bot;

pub(super) const NAME: &str = "ping";
const FOLLOWUP_DELAY: TimeDelta = TimeDelta::seconds(3);

pub(super) fn definition() -> Command {
    CommandBuilder::new(
        NAME,
        "Check that co-bot's gateway, job queue and Discord connection are working",
        CommandType::ChatInput,
    )
    .build()
}

pub(super) async fn run(
    bot: &Bot,
    interaction: &Interaction,
    latency: Option<Duration>,
) -> anyhow::Result<()> {
    let heartbeat = latency.map_or_else(
        || "not measured yet".to_owned(),
        |l| format!("{} ms", l.as_millis()),
    );
    // Answer first: the 3-second deadline doesn't wait for the queue.
    reply_ephemeral(
        bot,
        interaction,
        format!(
            "Pong! Gateway heartbeat: {heartbeat}. A queued job will follow up in a few seconds."
        ),
    )
    .await?;

    let now = Utc::now();
    let run_at = now + FOLLOWUP_DELAY;
    bot.jobs
        .schedule(
            PingFollowup {
                application_id: interaction.application_id,
                interaction_token: interaction.token.clone(),
                enqueued_at: now,
                run_at,
            },
            run_at,
        )
        .await?;
    Ok(())
}
