//! External API clients: Discord REST, Battle.net, Raider.io, Warcraft Logs,
//! wowaudit.
//!
//! Every base URL must be configurable (not a hardcoded constant), so tests
//! and local development can point a client at a fake server.

pub mod discord;
