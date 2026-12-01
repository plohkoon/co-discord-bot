//! Typed configuration, read once from the environment at startup and
//! validated before any subsystem starts. Names match the Rails app's where
//! the two overlap (`DATABASE_URL`, `PORT`).

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use anyhow::{Context, Result};
use co_core::database::DatabaseConfig;
use co_integrations::battle_net::BattleNetConfig;
use co_integrations::discord::DiscordConfig;
use co_integrations::raider_io::RaiderIoConfig;
use co_integrations::warcraft_logs::WarcraftLogsConfig;
use co_integrations::{Credentials, IntegrationsConfig};
use co_jobs::WorkerConfig;
use co_web::{AssetSource, WebConfig};

#[derive(Debug)]
pub struct Config {
    pub database: DatabaseConfig,
    pub jobs: JobsConfig,
    pub web: WebConfig,
    /// `None` without a bot token: the gateway stays off, so the web app can
    /// run locally before a Discord application exists.
    pub discord: Option<DiscordConfig>,
    pub integrations: IntegrationsConfig,
}

#[derive(Debug)]
pub struct JobsConfig {
    pub database: DatabaseConfig,
    pub worker: WorkerConfig,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let var = |name: &str| get(name).filter(|v| !v.trim().is_empty());
        let or = |name: &str, default: &str| var(name).unwrap_or_else(|| default.into());

        let bind_ip: IpAddr = or("BIND_ADDRESS", "127.0.0.1")
            .parse()
            .context("BIND_ADDRESS must be an IP address, e.g. 127.0.0.1 or 0.0.0.0")?;
        let port: u16 = or("PORT", "3001")
            .parse()
            .context("PORT must be a number from 0 to 65535")?;
        let pool_size: u32 = or("DATABASE_POOL_SIZE", "4")
            .parse()
            .context("DATABASE_POOL_SIZE must be a positive number")?;
        anyhow::ensure!(pool_size > 0, "DATABASE_POOL_SIZE must be at least 1");
        let concurrency: usize = or("JOB_CONCURRENCY", "4")
            .parse()
            .context("JOB_CONCURRENCY must be a positive number")?;
        anyhow::ensure!(concurrency > 0, "JOB_CONCURRENCY must be at least 1");

        let assets = match var("VITE_DEV_SERVER") {
            Some(url) => AssetSource::DevServer(url),
            None => AssetSource::Build(PathBuf::from(or("FRONTEND_DIST", "frontend/dist"))),
        };

        // Both halves or neither: one without the other is a typo, and would
        // otherwise only surface as every lookup failing.
        let credentials = |id: &str, secret: &str| -> Result<Option<Credentials>> {
            match (var(id), var(secret)) {
                (Some(client_id), Some(client_secret)) => Ok(Some(Credentials {
                    client_id,
                    client_secret,
                })),
                (None, None) => Ok(None),
                _ => anyhow::bail!("set both {id} and {secret}, or neither"),
            }
        };
        let integrations = IntegrationsConfig {
            battle_net: credentials("BLIZZARD_CLIENT_ID", "BLIZZARD_CLIENT_SECRET")?
                .map(BattleNetConfig::new),
            raider_io: RaiderIoConfig::new(var("RAIDER_IO_API_KEY")),
            warcraft_logs: credentials("WARCRAFTLOGS_CLIENT_ID", "WARCRAFTLOGS_CLIENT_SECRET")?
                .map(WarcraftLogsConfig::new),
            wow_audit: Default::default(),
        };

        Ok(Self {
            database: DatabaseConfig {
                url: or("DATABASE_URL", "storage/rust_development.sqlite3"),
                pool_size,
            },
            jobs: JobsConfig {
                database: DatabaseConfig {
                    url: or("JOBS_DATABASE_URL", "storage/rust_jobs.sqlite3"),
                    // A connection per running job, plus one for the worker.
                    pool_size: concurrency as u32 + 1,
                },
                worker: WorkerConfig {
                    concurrency,
                    ..WorkerConfig::default()
                },
            },
            web: WebConfig {
                bind: SocketAddr::new(bind_ip, port),
                assets,
            },
            discord: var("DISCORD_BOT_TOKEN").map(|token| DiscordConfig {
                token,
                api_proxy: var("DISCORD_API_PROXY"),
            }),
            integrations,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn config(vars: &[(&str, &str)]) -> Result<Config> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|name| vars.get(name).cloned())
    }

    #[test]
    fn defaults_suit_local_development() {
        let config = config(&[]).unwrap();
        assert_eq!(config.web.bind, "127.0.0.1:3001".parse().unwrap());
        assert_eq!(config.database.url, "storage/rust_development.sqlite3");
        assert!(matches!(config.web.assets, AssetSource::Build(_)));
        assert_eq!(config.jobs.database.url, "storage/rust_jobs.sqlite3");
        assert_eq!(config.jobs.worker.concurrency, 4);
        assert!(config.discord.is_none(), "no token, no gateway");
    }

    #[test]
    fn integrations_switch_on_with_their_credentials() {
        let config = config(&[
            ("BLIZZARD_CLIENT_ID", "id"),
            ("BLIZZARD_CLIENT_SECRET", "blizzard-secret"),
            ("RAIDER_IO_API_KEY", "rio-key"),
        ])
        .unwrap();
        assert!(config.integrations.battle_net.is_some());
        assert!(config.integrations.warcraft_logs.is_none());
        let debug = format!("{config:?}");
        assert!(!debug.contains("blizzard-secret") && !debug.contains("rio-key"));

        let half = config_err(&[("WARCRAFTLOGS_CLIENT_ID", "id")]);
        assert!(half.contains("set both WARCRAFTLOGS_CLIENT_ID and WARCRAFTLOGS_CLIENT_SECRET"));
    }

    fn config_err(vars: &[(&str, &str)]) -> String {
        config(vars).unwrap_err().to_string()
    }

    #[test]
    fn the_bot_token_never_reaches_debug_output() {
        let config = config(&[("DISCORD_BOT_TOKEN", "secret-token")]).unwrap();
        assert_eq!(config.discord.as_ref().unwrap().token, "secret-token");
        assert!(!format!("{config:?}").contains("secret-token"));
    }

    #[test]
    fn production_style_settings() {
        let config = config(&[
            ("BIND_ADDRESS", "0.0.0.0"),
            ("PORT", "8080"),
            ("DATABASE_URL", "sqlite3:///data/production.sqlite3"),
            ("VITE_DEV_SERVER", ""),
        ])
        .unwrap();
        assert_eq!(config.web.bind, "0.0.0.0:8080".parse().unwrap());
        assert!(
            matches!(config.web.assets, AssetSource::Build(_)),
            "blank counts as unset"
        );
    }

    #[test]
    fn bad_values_say_what_was_expected() {
        let error = config(&[("PORT", "eighty")]).unwrap_err();
        assert!(error.to_string().contains("PORT must be a number"));
    }
}
