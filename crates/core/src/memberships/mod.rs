//! A person's standing on a team (`team_memberships`): the durable
//! person×team anchor that applications and notes hang off.

mod model;
pub mod repository;

pub use model::{MembershipStatus, TeamMembership};
