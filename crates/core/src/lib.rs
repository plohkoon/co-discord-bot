//! Domain core: models, repositories, services and business rules.
//!
//! Must not depend on the web, jobs, Discord or integrations crates. When core
//! needs one of their capabilities, it defines the interface here and the
//! executable injects the implementation (RUST_MIGRATION.md §8.6).
//!
//! Guild-owned queries take the guild id and filter on it. Rails gets that
//! from `acts_as_tenant`; here it's explicit in every signature.

pub mod database;
mod enums;
pub mod guilds;
pub mod memberships;
pub mod questions;
pub mod roster;
pub mod schema;
pub mod teams;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;
