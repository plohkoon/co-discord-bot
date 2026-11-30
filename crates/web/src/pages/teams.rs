use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::response::Response;
use co_core::guilds::Guild;
use co_core::memberships::{self, MembershipStatus, TeamMembership};
use co_core::questions::{self, ApplicationQuestion, QuestionStyle};
use co_core::{roster, teams};
use serde::Serialize;
use ts_rs::TS;

use super::guilds::{back_to_dashboard, installed_guild};
use super::{GuildRef, Lookup, count, iso8601, presence};
use crate::error::AppError;
use crate::inertia::Inertia;
use crate::state::AppState;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamPageProps {
    guild: GuildRef,
    team: TeamDetails,
    counts: MemberCounts,
    /// Pending, then active, then archived; most recently updated first.
    members: Vec<MemberRow>,
    questions: Vec<QuestionRow>,
    /// Discord modals hold at most this many inputs.
    max_questions: u32,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamDetails {
    id: i32,
    name: String,
    emote: Option<String>,
    description: Option<String>,
    category: Option<String>,
    team_type: Option<String>,
    game: String,
    progression: Option<String>,
    requirements: Option<String>,
    date_and_time: Option<String>,
    current_needs: Option<String>,
    position: i32,
    recruiting: bool,
    /// What the roster shows instead of Apply while not recruiting.
    closed_message: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberCounts {
    active: u32,
    pending: u32,
    archived: u32,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberRow {
    id: i32,
    /// The username, or the Discord id when there isn't one.
    name: String,
    /// The raw username (may be empty), for the letter avatar.
    username: String,
    status: MemberStatus,
    application_count: u32,
    updated_at: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum MemberStatus {
    Pending,
    Active,
    Archived,
}

impl From<MembershipStatus> for MemberStatus {
    fn from(status: MembershipStatus) -> Self {
        match status {
            MembershipStatus::Pending => Self::Pending,
            MembershipStatus::Active => Self::Active,
            MembershipStatus::Archived => Self::Archived,
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuestionRow {
    id: i32,
    label: String,
    description: Option<String>,
    style: QuestionKind,
    required: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QuestionKind {
    Short,
    Paragraph,
    Choice,
    Checkboxes,
    YesNo,
}

impl From<QuestionStyle> for QuestionKind {
    fn from(style: QuestionStyle) -> Self {
        match style {
            QuestionStyle::Short => Self::Short,
            QuestionStyle::Paragraph => Self::Paragraph,
            QuestionStyle::Choice => Self::Choice,
            QuestionStyle::Checkboxes => Self::Checkboxes,
            QuestionStyle::YesNo => Self::YesNo,
        }
    }
}

struct TeamData {
    guild: Guild,
    team: teams::Team,
    members: Vec<TeamMembership>,
    app_counts: HashMap<i32, i64>,
    questions: Vec<ApplicationQuestion>,
    categories: Vec<roster::TeamCategory>,
    team_types: Vec<roster::TeamType>,
}

pub async fn show(
    State(state): State<AppState>,
    Path((guild_id, id)): Path<(String, String)>,
    inertia: Inertia,
) -> Result<Response, AppError> {
    let lookup = state
        .db
        .run(move |conn| {
            let Some(guild) = installed_guild(conn, &guild_id)? else {
                return Ok(Lookup::NoGuild);
            };
            // Scoped to the guild: another guild's team id is a 404 here,
            // exactly as if it didn't exist.
            let team = match id.parse() {
                Ok(id) => teams::repository::find(conn, guild.id, id)?,
                Err(_) => None,
            };
            let Some(team) = team else {
                return Ok(Lookup::Missing);
            };
            Ok(Lookup::Found(TeamData {
                members: memberships::repository::for_team(conn, guild.id, team.id)?,
                app_counts: memberships::repository::application_counts(conn, guild.id, team.id)?,
                questions: questions::repository::for_team(conn, guild.id, team.id)?,
                categories: roster::categories(conn, guild.id)?,
                team_types: roster::team_types(conn, guild.id)?,
                guild,
                team,
            }))
        })
        .await?;
    let TeamData {
        guild,
        team,
        members,
        app_counts,
        questions,
        categories,
        team_types,
    } = match lookup {
        Lookup::Found(data) => data,
        Lookup::NoGuild => return Ok(back_to_dashboard()),
        Lookup::Missing => return Err(AppError::NotFound),
    };

    let mut counts = MemberCounts {
        active: 0,
        pending: 0,
        archived: 0,
    };
    for member in &members {
        match member.status {
            MembershipStatus::Pending => counts.pending += 1,
            MembershipStatus::Active => counts.active += 1,
            MembershipStatus::Archived => counts.archived += 1,
        }
    }

    let category = team
        .team_category_id
        .and_then(|id| categories.into_iter().find(|c| c.id == id))
        .map(|c| c.name);
    let team_type = team
        .team_type_id
        .and_then(|id| team_types.into_iter().find(|t| t.id == id))
        .map(|t| t.name);

    let details = TeamDetails {
        closed_message: team.resolved_closed_message(),
        game: team.game().name().to_owned(),
        id: team.id,
        name: team.name,
        emote: presence(team.emote),
        description: presence(team.description),
        category,
        team_type,
        progression: presence(team.progression),
        requirements: presence(team.requirements),
        date_and_time: presence(team.date_and_time),
        current_needs: presence(team.current_needs),
        position: team.position,
        recruiting: team.recruiting,
    };

    Ok(inertia.render(
        "Teams/Show",
        TeamPageProps {
            guild: GuildRef::from(&guild),
            team: details,
            counts,
            members: members
                .into_iter()
                .map(|m| MemberRow {
                    id: m.id,
                    name: m.display_name(),
                    application_count: count(app_counts.get(&m.id).copied().unwrap_or(0)),
                    status: m.status.into(),
                    updated_at: iso8601(m.updated_at),
                    username: m.discord_username,
                })
                .collect(),
            questions: questions
                .into_iter()
                .map(|q| QuestionRow {
                    id: q.id,
                    label: q.label,
                    description: presence(q.description),
                    style: q.style.into(),
                    required: q.required,
                })
                .collect(),
            max_questions: questions::MAX_PER_TEAM as u32,
        },
    ))
}
