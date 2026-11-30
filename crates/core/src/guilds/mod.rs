//! Discord servers the bot has been installed in. A guild's primary key is its
//! Discord snowflake, and every guild-owned table is scoped by it.

mod model;
pub mod repository;

pub use model::Guild;
