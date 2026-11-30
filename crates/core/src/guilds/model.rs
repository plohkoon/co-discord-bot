use chrono::NaiveDateTime;
use diesel::prelude::*;

/// A row of `guilds`. Timestamps are UTC, as Rails writes them.
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::guilds, check_for_backend(diesel::sqlite::Sqlite))]
pub struct Guild {
    /// The Discord snowflake. Exceeds JavaScript's safe integer range, so it
    /// must cross into page props as a string.
    pub id: i64,
    pub name: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub time_zone: String,
    pub invite_url: Option<String>,
    pub log_channel_id: Option<i64>,
    pub important_log_channel_id: Option<i64>,
    pub events_channel_id: Option<i64>,
    pub team_proposals_channel_id: Option<i64>,
    /// Set when the bot is kicked. Rows are never deleted, so re-inviting the
    /// bot restores everything.
    pub removed_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl Guild {
    pub fn is_installed(&self) -> bool {
        self.removed_at.is_none()
    }
}
