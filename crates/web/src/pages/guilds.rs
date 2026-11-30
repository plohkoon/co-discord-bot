use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::response::{IntoResponse, Redirect, Response};
use co_core::guilds::{self, Guild};
use co_core::memberships::repository::StatusCounts;
use co_core::{memberships, questions, roster, teams};
use diesel::{QueryResult, SqliteConnection};
use serde::Serialize;
use ts_rs::TS;

use super::{GuildRef, Lookup, count, presence};
use crate::error::AppError;
use crate::inertia::Inertia;
use crate::state::AppState;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GuildPageProps {
    guild: GuildRef,
    /// Recruiting first, then roster position, then name.
    teams: Vec<TeamRow>,
    categories: Vec<CategoryRow>,
    team_types: Vec<TeamTypeRow>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamRow {
    id: i32,
    name: String,
    /// May contain custom emotes in mention form (`<:name:id>`).
    description: Option<String>,
    active_count: u32,
    pending_count: u32,
    question_count: u32,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CategoryRow {
    id: i32,
    name: String,
    about: Option<String>,
    proposals_enabled: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamTypeRow {
    id: i32,
    name: String,
}

/// Rails' `GuildScoping#set_guild`: a guild that doesn't exist, or that the
/// bot was removed from, sends the visitor back to the dashboard. (Rails
/// attaches a flash alert saying which; flash arrives with sessions in
/// Phase 3.) An id that isn't a number can't exist either.
pub(super) fn installed_guild(conn: &mut SqliteConnection, id: &str) -> QueryResult<Option<Guild>> {
    let Ok(id) = id.parse() else { return Ok(None) };
    Ok(guilds::repository::find(conn, id)?.filter(Guild::is_installed))
}

pub(super) fn back_to_dashboard() -> Response {
    Redirect::to("/").into_response()
}

struct GuildData {
    guild: Guild,
    teams: Vec<teams::Team>,
    member_counts: HashMap<i32, StatusCounts>,
    question_counts: HashMap<i32, i64>,
    categories: Vec<roster::TeamCategory>,
    team_types: Vec<roster::TeamType>,
}

pub async fn show(
    State(state): State<AppState>,
    Path(id): Path<String>,
    inertia: Inertia,
) -> Result<Response, AppError> {
    let lookup = state
        .db
        .run(move |conn| {
            let Some(guild) = installed_guild(conn, &id)? else {
                return Ok(Lookup::NoGuild);
            };
            Ok(Lookup::Found(GuildData {
                teams: teams::repository::recruiting_first(conn, guild.id)?,
                member_counts: memberships::repository::counts_by_team(conn, guild.id)?,
                question_counts: questions::repository::count_by_team(conn, guild.id)?,
                categories: roster::categories(conn, guild.id)?,
                team_types: roster::team_types(conn, guild.id)?,
                guild,
            }))
        })
        .await?;
    let GuildData {
        guild,
        teams: team_rows,
        member_counts,
        question_counts,
        categories,
        team_types,
    } = match lookup {
        Lookup::Found(data) => data,
        Lookup::NoGuild | Lookup::Missing => return Ok(back_to_dashboard()),
    };

    let teams = team_rows
        .into_iter()
        .map(|team| {
            let members = member_counts.get(&team.id).copied().unwrap_or_default();
            TeamRow {
                active_count: count(members.active),
                pending_count: count(members.pending),
                question_count: count(question_counts.get(&team.id).copied().unwrap_or(0)),
                id: team.id,
                name: team.name,
                description: presence(team.description),
            }
        })
        .collect();

    Ok(inertia.render(
        "Guilds/Show",
        GuildPageProps {
            guild: GuildRef::from(&guild),
            teams,
            categories: categories
                .into_iter()
                .map(|c| CategoryRow {
                    id: c.id,
                    name: c.name,
                    about: presence(c.about),
                    proposals_enabled: c.proposals_enabled,
                })
                .collect(),
            team_types: team_types
                .into_iter()
                .map(|t| TeamTypeRow {
                    id: t.id,
                    name: t.name,
                })
                .collect(),
        },
    ))
}
