//! Discord gateway, slash commands, interactions and gateway events.
//!
//! Business workflows live in `co-core`; this crate only translates Discord
//! in and out of them. Anything slow or retryable goes to the job queue
//! rather than running on the gateway's event path.
//!
//! ```text
//! Discord ──websocket──▶ gateway::run ──spawn per event──▶ events::dispatch
//!                                                            ├─ Ready         remember the application id
//!                                                            ├─ GuildCreate   register slash commands
//!                                                            └─ Interaction   commands::handle ──▶ REST reply
//!                                                                                            └──▶ Queue (jobs)
//! ```

mod bot;
mod commands;
mod events;
mod gateway;

pub use bot::Bot;
pub use gateway::{INTENTS, run};

#[cfg(test)]
mod tests;
