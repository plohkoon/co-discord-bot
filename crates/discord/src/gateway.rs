//! The gateway connection: one shard (Discord requires more only past 2,500
//! guilds), reading events and handing each to its own task.

use std::time::Duration;

use anyhow::bail;
use tokio_util::sync::CancellationToken;
use twilight_gateway::{
    CloseFrame, Event, EventTypeFlags, Intents, Shard, ShardId, ShardState, StreamExt as _,
};

use crate::bot::Bot;
use crate::events;

/// Only what the handlers use: every intent adds events to receive and parse.
/// GUILDS brings GUILD_CREATE, which is when commands get registered.
/// Interactions need no intent. Later phases add GUILD_MEMBERS (role sync),
/// GUILD_MESSAGES + MESSAGE_CONTENT (message actions) and
/// GUILD_SCHEDULED_EVENTS, matching the Rails runner.
pub const INTENTS: Intents = Intents::GUILDS;

/// Run the gateway until `shutdown` is cancelled. Returns an error if Discord
/// closes the connection for good (a bad token, intents the application isn't
/// approved for), so the supervisor restarts the process. Ordinary
/// disconnects are resumed by the shard itself.
pub async fn run(token: String, bot: Bot, shutdown: CancellationToken) -> anyhow::Result<()> {
    let mut shard = Shard::new(ShardId::ONE, token, INTENTS);
    // Events outside this set are skipped before they're even parsed.
    let wanted =
        EventTypeFlags::READY | EventTypeFlags::GUILD_CREATE | EventTypeFlags::INTERACTION_CREATE;
    let mut closing = false;
    tracing::info!(intents = ?INTENTS, "connecting to the Discord gateway");

    loop {
        let item = tokio::select! {
            () = shutdown.cancelled(), if !closing => {
                tracing::info!("closing the gateway connection");
                shard.close(CloseFrame::NORMAL);
                closing = true;
                continue;
            }
            item = shard.next_event(wanted) => item,
        };
        match item {
            Some(Ok(Event::GatewayClose(_))) if closing => return Ok(()),
            Some(Ok(Event::GatewayClose(frame))) => {
                if shard.state() == ShardState::FatallyClosed {
                    bail!(
                        "Discord closed the gateway for good ({frame:?}): check DISCORD_BOT_TOKEN \
                         and that this application may use intents {INTENTS:?}"
                    );
                }
                tracing::warn!(?frame, "gateway disconnected; reconnecting");
            }
            Some(Ok(event)) => {
                let latency: Option<Duration> = shard.latency().average();
                // A task per event, like discordrb's thread per event: a slow
                // handler must not hold up heartbeats or other events.
                tokio::spawn(events::dispatch(bot.clone(), event, latency));
            }
            // Receive and parse errors: the shard reconnects by itself.
            Some(Err(error)) => tracing::warn!(%error, "gateway error"),
            None if closing => return Ok(()),
            None => bail!("the gateway connection ended unexpectedly"),
        }
    }
}
