//! One handler per gateway event type.

use std::time::Duration;

use tracing::Instrument;
use twilight_gateway::Event;
use twilight_model::gateway::payload::incoming::{GuildCreate, Ready};

use crate::bot::Bot;
use crate::commands;

pub(crate) async fn dispatch(bot: Bot, event: Event, latency: Option<Duration>) {
    let kind = event.kind();
    let span = tracing::info_span!("event", ?kind);
    let result = async {
        match event {
            Event::Ready(ready) => on_ready(&bot, &ready),
            Event::GuildCreate(guild) => on_guild_create(&bot, &guild).await,
            Event::InteractionCreate(interaction) => {
                commands::handle(&bot, interaction.0, latency).await
            }
            _ => Ok(()),
        }
    }
    .instrument(span.clone())
    .await;
    if let Err(error) = result {
        span.in_scope(|| tracing::error!(error = format!("{error:#}"), "event handler failed"));
    }
}

fn on_ready(bot: &Bot, ready: &Ready) -> anyhow::Result<()> {
    bot.set_application_id(ready.application.id);
    tracing::info!(
        user = %ready.user.name,
        application = %ready.application.id,
        guilds = ready.guilds.len(),
        "gateway ready"
    );
    Ok(())
}

/// Sent for every guild after READY, and when the bot joins a new one.
/// Registering per guild, as the Rails registry does, makes command changes
/// show up immediately. `set_guild_commands` replaces this application's
/// whole command list in the guild, so commands removed from the code are
/// pruned too.
async fn on_guild_create(bot: &Bot, guild: &GuildCreate) -> anyhow::Result<()> {
    let GuildCreate::Available(guild) = guild else {
        // A guild in an outage: it arrives again as Available afterwards.
        return Ok(());
    };
    let Some(application_id) = bot.application_id() else {
        anyhow::bail!("GUILD_CREATE before READY");
    };
    let definitions = commands::definitions();
    bot.http
        .interaction(application_id)
        .set_guild_commands(guild.id, &definitions)
        .await?;
    tracing::info!(guild = %guild.name, guild_id = %guild.id, commands = definitions.len(), "registered commands");
    Ok(())
}
