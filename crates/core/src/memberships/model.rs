use chrono::NaiveDateTime;
use diesel::prelude::*;

use crate::enums::integer_enum;

integer_enum! {
    /// `team_memberships.status`.
    pub enum MembershipStatus in "team_memberships.status" {
        /// Applied, not yet decided.
        Pending = 0,
        /// Accepted, or holds the team role.
        Active = 1,
        /// Rejected, removed, or left.
        Archived = 2,
    }
}

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::team_memberships, check_for_backend(diesel::sqlite::Sqlite))]
pub struct TeamMembership {
    pub id: i32,
    pub guild_id: i64,
    pub team_id: i32,
    pub discord_user_id: i64,
    /// Empty when the bot has never seen the member's name.
    pub discord_username: String,
    pub status: MembershipStatus,
    pub joined_at: Option<NaiveDateTime>,
    pub left_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl TeamMembership {
    /// The username, or the raw Discord id when there isn't one.
    pub fn display_name(&self) -> String {
        if self.discord_username.trim().is_empty() {
            self.discord_user_id.to_string()
        } else {
            self.discord_username.clone()
        }
    }
}
