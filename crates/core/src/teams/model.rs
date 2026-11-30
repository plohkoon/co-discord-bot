use chrono::NaiveDateTime;
use diesel::prelude::*;

/// A row of `teams`, minus the columns nothing reads yet. Deliberately omits
/// `wowaudit_api_key`: a stored credential has no business in a struct that
/// gets passed to views.
#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::teams, check_for_backend(diesel::sqlite::Sqlite))]
pub struct Team {
    pub id: i32,
    pub guild_id: i64,
    pub name: String,
    pub slug: Option<String>,
    /// Unicode, or a custom emote in mention form (`<:name:id>`).
    pub emote: Option<String>,
    /// The short bio shown under the name in the roster.
    pub description: Option<String>,
    pub progression: Option<String>,
    pub requirements: Option<String>,
    pub date_and_time: Option<String>,
    pub current_needs: Option<String>,
    /// Sort order within the roster; lower first.
    pub position: i32,
    pub recruiting: bool,
    pub closed_message: Option<String>,
    pub collect_character: bool,
    pub game: String,
    pub team_category_id: Option<i32>,
    pub team_type_id: Option<i32>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Which WoW game a team plays (`teams.game`). Rails' `WowGame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Retail,
    Forever,
}

impl Game {
    /// Rails' `WowGame.fetch`: anything unrecognised is Retail.
    pub fn from_key(key: &str) -> Self {
        match key {
            "forever" => Self::Forever,
            _ => Self::Retail,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Retail => "World of Warcraft (Retail)",
            Self::Forever => "WoW: Forever",
        }
    }
}

impl Team {
    pub fn game(&self) -> Game {
        Game::from_key(&self.game)
    }
}

/// Shown on the roster in place of the Apply button when a team isn't
/// recruiting and hasn't set its own message. `{team}` becomes the name.
pub const DEFAULT_CLOSED_MESSAGE: &str = "🔒 Not currently recruiting — check back soon!";

impl Team {
    /// The roster's "not recruiting" notice: the team's own message, or the
    /// default, with `{team}` expanded. (`{user}` expands to nothing: it's a
    /// public line, not a DM.)
    pub fn resolved_closed_message(&self) -> String {
        let template = self
            .closed_message
            .as_deref()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or(DEFAULT_CLOSED_MESSAGE);
        render_message(template, &self.name, "")
    }
}

/// Expands `{team}` and `{user}` in one pass, so a team name that itself
/// contains `{user}` is inserted literally rather than expanded again.
fn render_message(template: &str, team: &str, user_mention: &str) -> String {
    let mut out = String::with_capacity(template.len() + team.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if let Some(after) = tail.strip_prefix("{team}") {
            out.push_str(team);
            rest = after;
        } else if let Some(after) = tail.strip_prefix("{user}") {
            out.push_str(user_mention);
            rest = after;
        } else {
            out.push('{');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_expand_once() {
        assert_eq!(
            render_message("{team} wants {user} {x} {", "Raid {user}", "@me"),
            "Raid {user} wants @me {x} {"
        );
    }
}
