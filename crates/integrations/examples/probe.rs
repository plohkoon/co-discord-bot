//! Call the live APIs with your own credentials, to check the clients (and
//! the response shapes they expect) against the real services.
//!
//! ```text
//! cargo run -p co-integrations --example probe -- character us area-52 Name
//! cargo run -p co-integrations --example probe -- token-price eu
//! cargo run -p co-integrations --example probe -- rate-limit
//! WOWAUDIT_KEY=… cargo run -p co-integrations --example probe -- wowaudit
//! ```
//!
//! Reads `BLIZZARD_CLIENT_ID/SECRET`, `WARCRAFTLOGS_CLIENT_ID/SECRET` and
//! `RAIDER_IO_API_KEY` from the environment, `.env.rust`, then the Rails
//! `.env` (the same API credentials work for both apps). Prints summaries,
//! never credentials.

use co_integrations::battle_net::{BattleNetConfig, Region};
use co_integrations::raider_io::{CHARACTER_FIELDS, RaiderIoConfig};
use co_integrations::warcraft_logs::WarcraftLogsConfig;
use co_integrations::wow_audit::TeamKey;
use co_integrations::{Credentials, Integrations, IntegrationsConfig};

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn credentials(id: &str, secret: &str) -> Option<Credentials> {
    Some(Credentials {
        client_id: var(id)?,
        client_secret: var(secret)?,
    })
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::from_filename(".env.rust");
    let _ = dotenvy::from_filename(".env");
    let apis = Integrations::new(IntegrationsConfig {
        battle_net: credentials("BLIZZARD_CLIENT_ID", "BLIZZARD_CLIENT_SECRET")
            .map(BattleNetConfig::new),
        raider_io: RaiderIoConfig::new(var("RAIDER_IO_API_KEY")),
        warcraft_logs: credentials("WARCRAFTLOGS_CLIENT_ID", "WARCRAFTLOGS_CLIENT_SECRET")
            .map(WarcraftLogsConfig::new),
        wow_audit: Default::default(),
    });
    println!("configured: {:?}", apis.enabled());

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["character", region, realm, name] => character(&apis, region, realm, name).await,
        ["token-price", region] => match apis.battle_net() {
            Ok(bnet) => println!("{:?}", bnet.token_price(Region::parse_or_us(region)).await),
            Err(e) => println!("{e}"),
        },
        ["rate-limit"] => match apis.warcraft_logs() {
            Ok(wcl) => println!("{:?}", wcl.rate_limit().await),
            Err(e) => println!("{e}"),
        },
        ["wowaudit"] => match var("WOWAUDIT_KEY").as_deref().and_then(TeamKey::new) {
            Some(key) => match apis.wow_audit.characters(&key).await {
                Ok(roster) => println!(
                    "wowaudit: {} characters, first {:?}",
                    roster.len(),
                    roster.first()
                ),
                Err(e) => println!("wowaudit: {e}"),
            },
            None => println!("set WOWAUDIT_KEY to a team's key"),
        },
        _ => eprintln!(
            "usage: probe character <region> <realm-slug> <name> | token-price <region> | rate-limit | wowaudit"
        ),
    }
}

async fn character(apis: &Integrations, region: &str, realm: &str, name: &str) {
    match apis.battle_net() {
        Ok(bnet) => match bnet
            .character_profile(Region::parse_or_us(region), realm, name)
            .await
        {
            Ok(p) => println!(
                "Battle.net: {} level {} {:?} ilvl {:?}, guild {:?}",
                p.name,
                p.level,
                p.active_spec.map(|s| s.name),
                p.equipped_item_level,
                p.guild.map(|g| g.name)
            ),
            Err(e) => println!("Battle.net: {e}"),
        },
        Err(e) => println!("{e}"),
    }

    match apis
        .raider_io
        .character_profile(region, realm, name, CHARACTER_FIELDS)
        .await
    {
        Ok(c) => println!(
            "Raider.io: {:?} {:?}, seasons {:?}, raids {:?}",
            c.active_spec_name,
            c.active_spec_role,
            c.mythic_plus_scores_by_season
                .iter()
                .map(|s| (&s.season, s.scores.all))
                .collect::<Vec<_>>(),
            c.raid_progression
                .iter()
                .filter(|(_, r)| !r.summary.is_empty())
                .map(|(slug, r)| (slug, &r.summary))
                .collect::<Vec<_>>()
        ),
        Err(e) => println!("Raider.io: {e}"),
    }

    match apis.warcraft_logs() {
        Ok(wcl) => match wcl.character_zone_rankings(name, realm, region, None).await {
            Ok(c) => println!(
                "Warcraft Logs: {} hidden={} best average {}",
                c.name, c.hidden, c.zone_rankings["bestPerformanceAverage"]
            ),
            Err(e) => println!("Warcraft Logs: {e}"),
        },
        Err(e) => println!("{e}"),
    }
}
