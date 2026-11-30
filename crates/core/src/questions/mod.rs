//! Per-team application questions (`application_questions`), shown in the
//! Discord `/apply` modal and the web apply form.

mod model;
pub mod repository;

pub use model::{ApplicationQuestion, MAX_PER_TEAM, QuestionStyle};
