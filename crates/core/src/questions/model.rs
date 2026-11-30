use diesel::prelude::*;

use crate::enums::integer_enum;

/// A Discord modal holds at most five inputs.
pub const MAX_PER_TEAM: usize = 5;

integer_enum! {
    /// `application_questions.style`: which Discord modal component asks it.
    pub enum QuestionStyle in "application_questions.style" {
        /// One-line text input.
        Short = 0,
        /// Multi-line text input.
        Paragraph = 1,
        /// Radio group, 2–10 options.
        Choice = 2,
        /// Checkbox group, 1–10 options.
        Checkboxes = 3,
        /// A single checkbox; never required, since Discord can't require one.
        YesNo = 4,
    }
}

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::application_questions, check_for_backend(diesel::sqlite::Sqlite))]
pub struct ApplicationQuestion {
    pub id: i32,
    pub guild_id: i64,
    pub team_id: i32,
    pub key: String,
    /// Discord caps it at 45 characters; longer prompts go in `description`.
    pub label: String,
    pub description: Option<String>,
    pub placeholder: Option<String>,
    pub style: QuestionStyle,
    pub required: bool,
    pub position: i32,
    /// JSON array of option labels, for choice and checkbox styles.
    pub options: Option<String>,
}
