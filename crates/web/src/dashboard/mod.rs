//! The landing page.
//!
//! Phase 1 placeholder: lists every installed guild with **no authentication**,
//! to prove the Rust app reads the Rails database and renders through Inertia.
//! Phase 3 replaces it with the real, login-gated dashboard; until then the
//! server binds to localhost only (see `BIND_ADDRESS`).

use axum::Router;
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use co_core::{guilds, teams};
use serde::Serialize;
use ts_rs::TS;

use crate::error::AppError;
use crate::inertia::Inertia;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(index))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeProps {
    guilds: Vec<GuildSummary>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GuildSummary {
    /// Discord snowflake, as a string: it exceeds `Number.MAX_SAFE_INTEGER`.
    id: String,
    name: String,
    team_count: u32,
}

async fn index(State(state): State<AppState>, inertia: Inertia) -> Result<Response, AppError> {
    let (rows, team_counts) = state
        .db
        .run(|conn| {
            Ok((
                guilds::repository::installed(conn)?,
                teams::repository::count_by_guild(conn)?,
            ))
        })
        .await?;

    let guilds = rows
        .into_iter()
        .map(|guild| GuildSummary {
            team_count: team_counts
                .get(&guild.id)
                .copied()
                .unwrap_or(0)
                .try_into()
                .unwrap_or(u32::MAX),
            id: guild.id.to_string(),
            name: guild.name,
        })
        .collect();

    Ok(inertia.render("Home", HomeProps { guilds }))
}
