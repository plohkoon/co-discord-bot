//! Slash commands: each module defines one command and its handler.

mod ping;

use std::time::Duration;

use twilight_model::application::command::Command;
use twilight_model::application::interaction::{Interaction, InteractionData};
use twilight_model::channel::message::MessageFlags;
use twilight_util::builder::interaction_response::ChannelMessageBuilder;

use crate::bot::Bot;

/// Every command this bot registers.
pub(crate) fn definitions() -> Vec<Command> {
    vec![ping::definition()]
}

pub(crate) async fn handle(
    bot: &Bot,
    interaction: Interaction,
    latency: Option<Duration>,
) -> anyhow::Result<()> {
    // Buttons, modals and autocomplete arrive here too, in later phases.
    let Some(InteractionData::ApplicationCommand(data)) = &interaction.data else {
        return Ok(());
    };
    tracing::info!(
        command = %data.name,
        user = ?interaction.author_id(),
        guild = ?interaction.guild_id,
        "command"
    );
    match data.name.as_str() {
        ping::NAME => ping::run(bot, &interaction, latency).await,
        other => {
            // Registered by an older build, or by another app on the same token.
            tracing::warn!(command = other, "unknown command");
            reply_ephemeral(bot, &interaction, "That command isn't available anymore.").await
        }
    }
}

/// Answer an interaction with a message only the invoker sees. Discord
/// requires an answer within 3 seconds, and exactly one.
pub(crate) async fn reply_ephemeral(
    bot: &Bot,
    interaction: &Interaction,
    content: impl Into<String>,
) -> anyhow::Result<()> {
    let response = ChannelMessageBuilder::new()
        .content(content)
        .flags(MessageFlags::EPHEMERAL)
        .build();
    bot.http
        .interaction(interaction.application_id)
        .create_response(interaction.id, &interaction.token, &response)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Discord rejects the whole list if one command breaks its limits, and
    /// only at registration time; check here instead.
    #[test]
    fn definitions_pass_discord_validation() {
        for command in definitions() {
            twilight_validate::command::command(&command)
                .unwrap_or_else(|e| panic!("/{}: {e}", command.name));
        }
    }
}
