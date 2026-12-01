//! External API clients: Discord REST, Battle.net, Raider.io, Warcraft Logs,
//! wowaudit.
//!
//! Every base URL is configurable (not a hardcoded constant), so tests and
//! local development can point a client at a fake server.
//!
//! Clients handle transport: authentication (including fetching and caching
//! client-credentials tokens), request building, response parsing and error
//! classification. Deciding when to refresh, and what to store, stays in
//! `co-core` and the jobs that call these (RUST_MIGRATION.md §13).
//!
//! Never call a client while holding a database transaction open.

pub mod battle_net;
pub mod discord;
mod http;
pub mod raider_io;
pub mod warcraft_logs;
pub mod wow_audit;

pub use http::{ApiError, Credentials, Http};

use battle_net::{BattleNet, BattleNetConfig};
use raider_io::{RaiderIo, RaiderIoConfig};
use warcraft_logs::{WarcraftLogs, WarcraftLogsConfig};
use wow_audit::{WowAudit, WowAuditConfig};

#[derive(Debug, Clone, Default)]
pub struct IntegrationsConfig {
    /// `None` without `BLIZZARD_CLIENT_ID/SECRET`.
    pub battle_net: Option<BattleNetConfig>,
    pub raider_io: RaiderIoConfig,
    /// `None` without `WARCRAFTLOGS_CLIENT_ID/SECRET`.
    pub warcraft_logs: Option<WarcraftLogsConfig>,
    pub wow_audit: WowAuditConfig,
}

/// The WoW-side clients, sharing one HTTP connection pool. Cheap to clone.
/// Services without credentials are `None`, and their features stay off, as
/// in the Rails app.
#[derive(Clone)]
pub struct Integrations {
    pub battle_net: Option<BattleNet>,
    /// Always available: it works without a key, only slower.
    pub raider_io: RaiderIo,
    pub warcraft_logs: Option<WarcraftLogs>,
    /// Always available: keys are per team and passed per call.
    pub wow_audit: WowAudit,
}

impl Integrations {
    pub fn new(config: IntegrationsConfig) -> Self {
        let http = Http::new();
        Self {
            battle_net: config.battle_net.map(|c| BattleNet::new(http.clone(), c)),
            raider_io: RaiderIo::new(http.clone(), config.raider_io),
            warcraft_logs: config
                .warcraft_logs
                .map(|c| WarcraftLogs::new(http.clone(), c)),
            wow_audit: WowAudit::new(http, config.wow_audit),
        }
    }

    /// Which services are switched on, for the startup log.
    pub fn enabled(&self) -> Vec<&'static str> {
        let mut enabled = vec!["Raider.io", "wowaudit"];
        if self.battle_net.is_some() {
            enabled.insert(0, "Battle.net");
        }
        if self.warcraft_logs.is_some() {
            enabled.push("Warcraft Logs");
        }
        enabled
    }

    pub fn battle_net(&self) -> Result<&BattleNet, ApiError> {
        self.battle_net.as_ref().ok_or(ApiError::NotConfigured {
            service: "Battle.net",
        })
    }

    pub fn warcraft_logs(&self) -> Result<&WarcraftLogs, ApiError> {
        self.warcraft_logs.as_ref().ok_or(ApiError::NotConfigured {
            service: "Warcraft Logs",
        })
    }
}

#[cfg(test)]
mod tests;
