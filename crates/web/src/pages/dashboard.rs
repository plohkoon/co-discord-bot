use axum::extract::State;
use axum::response::Response;
use co_core::guilds;
use serde::Serialize;
use ts_rs::TS;

use super::GuildRef;
use crate::error::AppError;
use crate::inertia::Inertia;
use crate::state::AppState;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DashboardProps {
    /// Guilds the bot is in. Rails narrows this to ones the user manages or
    /// belongs to, which needs login (Phase 3).
    guilds: Vec<GuildRef>,
    /// Guilds the bot was kicked from, offered for a re-invite.
    removed_guilds: Vec<GuildRef>,
}

pub async fn index(State(state): State<AppState>, inertia: Inertia) -> Result<Response, AppError> {
    let (installed, removed) = state
        .db
        .run(|conn| {
            Ok((
                guilds::repository::installed(conn)?,
                guilds::repository::removed(conn)?,
            ))
        })
        .await?;

    Ok(inertia.render(
        "Dashboard",
        DashboardProps {
            guilds: installed.iter().map(GuildRef::from).collect(),
            removed_guilds: removed.iter().map(GuildRef::from).collect(),
        },
    ))
}
