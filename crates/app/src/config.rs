//! Typed configuration, read once from the environment at startup and
//! validated before any subsystem starts. Names match the Rails app's where
//! the two overlap (`DATABASE_URL`, `PORT`).

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use anyhow::{Context, Result};
use co_core::database::DatabaseConfig;
use co_web::{AssetSource, WebConfig};

#[derive(Debug)]
pub struct Config {
    pub database: DatabaseConfig,
    pub web: WebConfig,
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

        let assets = match var("VITE_DEV_SERVER") {
            Some(url) => AssetSource::DevServer(url),
            None => AssetSource::Build(PathBuf::from(or("FRONTEND_DIST", "frontend/dist"))),
        };

        Ok(Self {
            database: DatabaseConfig {
                url: or("DATABASE_URL", "storage/rust_development.sqlite3"),
                pool_size,
            },
            web: WebConfig {
                bind: SocketAddr::new(bind_ip, port),
                assets,
            },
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
