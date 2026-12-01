//! Each client against a fake of its service: what it sends (auth, paths,
//! query) and how it reads each kind of answer, including every quirk the
//! Rails clients document.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, Request};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

use crate::battle_net::{BattleNet, BattleNetConfig, Region};
use crate::raider_io::{CHARACTER_FIELDS, RaiderIo, RaiderIoConfig};
use crate::warcraft_logs::{WarcraftLogs, WarcraftLogsConfig};
use crate::wow_audit::{TeamKey, WowAudit, WowAuditConfig};
use crate::{ApiError, Credentials, Http};

/// What the fake saw: method, path, query, Authorization header, body.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    query: HashMap<String, String>,
    auth: Option<String>,
    body: String,
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// Serve `app` on a free port, recording every request. Returns the base URL.
async fn serve(app: Router) -> (String, Log) {
    let log = Log::default();
    let recorder = log.clone();
    let app = app.layer(axum::middleware::from_fn(
        move |request: Request, next: axum::middleware::Next| {
            let log = recorder.clone();
            async move {
                let (parts, body) = request.into_parts();
                let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
                let query = parts.uri.query().map(url_pairs).unwrap_or_default();
                log.lock().unwrap().push(Seen {
                    path: parts.uri.path().to_owned(),
                    query,
                    auth: parts
                        .headers
                        .get(header::AUTHORIZATION)
                        .map(|v| v.to_str().unwrap().to_owned()),
                    body: String::from_utf8_lossy(&bytes).into_owned(),
                });
                next.run(Request::from_parts(parts, axum::body::Body::from(bytes)))
                    .await
            }
        },
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, log)
}

fn url_pairs(query: &str) -> HashMap<String, String> {
    reqwest::Url::parse(&format!("http://x/?{query}"))
        .unwrap()
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn http() -> Http {
    crate::discord::install_crypto_provider();
    Http::new()
}

fn credentials() -> Credentials {
    Credentials {
        client_id: "app-id".into(),
        client_secret: "app-secret".into(),
    }
}

/// A token endpoint that hands out `token-1`, `token-2`, … per request.
fn token_route() -> Router {
    let minted = Arc::new(Mutex::new(0));
    Router::new().route(
        "/token",
        post(move || {
            let minted = minted.clone();
            async move {
                let mut n = minted.lock().unwrap();
                *n += 1;
                axum::Json(json!({ "access_token": format!("token-{n}"), "expires_in": 86399 }))
            }
        }),
    )
}

fn status(code: u16, body: Value) -> Response {
    (StatusCode::from_u16(code).unwrap(), axum::Json(body)).into_response()
}

// --- Battle.net -----------------------------------------------------------

fn character_json() -> Value {
    json!({
        "id": 230_000_001u64,
        "name": "Ünstable",
        "level": 90,
        "equipped_item_level": 243,
        "average_item_level": 245,
        "last_login_timestamp": 1_785_174_057_000i64,
        "character_class": { "id": 8, "name": "Mage" },
        "race": { "id": 1, "name": "Human" },
        "active_spec": { "id": 64, "name": "Frost" },
        "realm": { "id": 3676, "name": "Area 52", "slug": "area-52" },
        "faction": { "type": "HORDE", "name": "Horde" },
        "gender": { "type": "FEMALE", "name": "Female" }
    })
}

async fn battle_net(app: Router) -> (BattleNet, Log) {
    let (base, log) = serve(token_route().merge(app)).await;
    let mut config = BattleNetConfig::new(credentials());
    config.api_url = format!("{base}/api/{{region}}");
    config.token_url = format!("{base}/token");
    (BattleNet::new(http(), config), log)
}

#[tokio::test]
async fn battle_net_mints_one_token_and_builds_blizzard_urls() {
    let (client, log) = battle_net(Router::new().route(
        "/api/{region}/profile/wow/character/{realm}/{name}",
        get(|| async { axum::Json(character_json()) }),
    ))
    .await;

    let profile = client
        .character_profile(Region::Eu, "area-52", "Ünstable")
        .await
        .unwrap();
    client
        .character_profile(Region::Eu, "area-52", "Ünstable")
        .await
        .unwrap();

    assert_eq!(profile.name, "Ünstable");
    assert_eq!(profile.equipped_item_level, Some(243));
    assert_eq!(profile.active_spec.unwrap().name, "Frost");
    assert!(profile.guild.is_none(), "guildless characters parse");
    assert_eq!(profile.faction.unwrap().kind, "HORDE");

    let log = log.lock().unwrap();
    let token_calls: Vec<_> = log.iter().filter(|s| s.path == "/token").collect();
    assert_eq!(token_calls.len(), 1, "token cached across calls");
    assert_eq!(
        token_calls[0].auth.as_deref(),
        Some("Basic YXBwLWlkOmFwcC1zZWNyZXQ="),
        "client id/secret as basic auth"
    );
    assert_eq!(token_calls[0].body, "grant_type=client_credentials");

    let api = log.iter().find(|s| s.path != "/token").unwrap();
    assert_eq!(
        api.path,
        "/api/eu/profile/wow/character/area-52/%C3%BCnstable"
    );
    assert_eq!(api.query["namespace"], "profile-eu");
    assert_eq!(api.query["locale"], "en_US");
    assert_eq!(api.auth.as_deref(), Some("Bearer token-1"));
}

#[tokio::test]
async fn battle_net_retries_once_with_a_fresh_token_after_a_401() {
    let (client, log) = battle_net(Router::new().route(
        "/api/{region}/data/wow/token/index",
        get(|headers: HeaderMap| async move {
            if headers[header::AUTHORIZATION] == "Bearer token-1" {
                status(401, json!({}))
            } else {
                axum::Json(json!({ "price": 2_789_420_000u64, "last_updated_timestamp": 1_785_174_057_000i64 }))
                    .into_response()
            }
        }),
    ))
    .await;

    let price = client.token_price(Region::Us).await.unwrap();

    assert_eq!(price.price, 2_789_420_000);
    let log = log.lock().unwrap();
    assert_eq!(log.iter().filter(|s| s.path == "/token").count(), 2);
    assert_eq!(log.last().unwrap().query["namespace"], "dynamic-us");
}

#[tokio::test]
async fn battle_net_classifies_failures() {
    let (client, _) = battle_net(
        Router::new()
            .route(
                "/api/{region}/profile/wow/character/gone/{name}",
                get(|| async { status(404, json!({})) }),
            )
            .route(
                "/api/{region}/profile/wow/character/busy/{name}",
                get(|| async {
                    (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "30")]).into_response()
                }),
            )
            .route(
                "/api/{region}/profile/wow/character/down/{name}",
                get(|| async { status(503, json!({})) }),
            )
            .route(
                "/api/{region}/profile/wow/character/odd/{name}",
                get(|| async { axum::Json(json!({ "unexpected": true })) }),
            ),
    )
    .await;
    let lookup = |realm: &'static str| {
        let client = client.clone();
        async move {
            client
                .character_profile(Region::Us, realm, "x")
                .await
                .unwrap_err()
        }
    };

    assert!(matches!(lookup("gone").await, ApiError::NotFound { .. }));
    let limited = lookup("busy").await;
    assert!(matches!(
        limited,
        ApiError::RateLimited { retry_after: Some(d), .. } if d == Duration::from_secs(30)
    ));
    assert!(limited.is_transient());
    let down = lookup("down").await;
    assert!(matches!(down, ApiError::Unavailable { .. }) && down.is_transient());
    let odd = lookup("odd").await;
    assert!(
        matches!(odd, ApiError::Rejected { .. }) && !odd.is_transient(),
        "{odd}"
    );
}

#[test]
fn unknown_regions_fall_back_to_us() {
    assert_eq!(Region::parse_or_us("EU"), Region::Eu);
    assert_eq!(Region::parse_or_us("cn"), Region::Us);
    assert_eq!(Region::parse_or_us(""), Region::Us);
}

// --- Raider.io ------------------------------------------------------------

async fn raider_io(app: Router, api_key: Option<&str>) -> (RaiderIo, Log) {
    let (base, log) = serve(app).await;
    let mut config = RaiderIoConfig::new(api_key.map(str::to_owned));
    config.base_url = base;
    (RaiderIo::new(http(), config), log)
}

#[tokio::test]
async fn raider_io_reads_scores_and_progression() {
    let (client, log) = raider_io(
        Router::new().route(
            "/characters/profile",
            get(|| async {
                axum::Json(json!({
                    "name": "Ünstable", "realm": "Area 52", "region": "us", "class": "Mage",
                    "active_spec_name": "Frost", "active_spec_role": "DPS",
                    "mythic_plus_scores_by_season": [{
                        "season": "season-mn-1",
                        "scores": { "all": 2950.5, "dps": 2950.5, "healer": 0, "tank": 0,
                                    "spec_0": 0, "spec_1": 0, "spec_2": 2950.5, "spec_3": 0 }
                    }],
                    "raid_progression": {
                        "tier-mn-1": { "summary": "6/9 M", "total_bosses": 9,
                                       "normal_bosses_killed": 9, "heroic_bosses_killed": 9,
                                       "mythic_bosses_killed": 6 },
                        "old-raid": { "summary": "", "total_bosses": 8 }
                    }
                }))
            }),
        ),
        Some("secret-key"),
    )
    .await;

    let character = client
        .character_profile("us", "area-52", "Ünstable", CHARACTER_FIELDS)
        .await
        .unwrap();

    assert_eq!(character.mythic_plus_scores_by_season[0].scores.all, 2950.5);
    assert_eq!(
        character.raid_progression["tier-mn-1"].mythic_bosses_killed,
        6
    );
    assert_eq!(character.raid_progression["old-raid"].summary, "");
    let seen = &log.lock().unwrap()[0];
    assert_eq!(
        seen.query["fields"],
        "mythic_plus_scores_by_season:current,raid_progression,gear"
    );
    assert_eq!(seen.query["name"], "Ünstable");
    assert_eq!(seen.query["access_key"], "secret-key");
}

#[tokio::test]
async fn raider_io_reads_its_400s_by_message() {
    let (client, _) = raider_io(
        Router::new().route(
            "/{endpoint}",
            get(
                |axum::extract::Path(endpoint): axum::extract::Path<String>| async move {
                    let message = match endpoint.as_str() {
                        "missing" => "Could not find requested character",
                        "probe" => "Requested unsupported expansion_id",
                        _ => "Invalid region",
                    };
                    status(
                        400,
                        json!({ "statusCode": 400, "error": "Bad Request", "message": message }),
                    )
                },
            ),
        ),
        None,
    )
    .await;

    let error = |path: &'static str| {
        let client = client.clone();
        async move { client.get::<Value>(path, &[]).await.unwrap_err() }
    };
    assert!(matches!(error("/missing").await, ApiError::NotFound { .. }));
    assert!(matches!(
        error("/probe").await,
        ApiError::Unsupported { .. }
    ));
    assert!(matches!(error("/other").await, ApiError::Rejected { .. }));
}

#[tokio::test]
async fn an_api_key_in_the_url_never_reaches_an_error_message() {
    crate::discord::install_crypto_provider();
    let mut config = RaiderIoConfig::new(Some("secret-key".into()));
    // Nothing listens on port 9: the request fails at connect time, which
    // is when reqwest would include the URL in its message.
    config.base_url = "http://127.0.0.1:9".into();
    let client = RaiderIo::new(Http::new(), config);

    let error = client
        .character_profile("us", "area-52", "x", CHARACTER_FIELDS)
        .await
        .unwrap_err();

    assert!(error.is_transient());
    assert!(!error.to_string().contains("secret-key"), "{error}");
    assert!(!format!("{error:?}").contains("secret-key"), "{error:?}");
    assert!(
        !format!("{:?}", RaiderIoConfig::new(Some("secret-key".into()))).contains("secret-key")
    );
}

#[test]
fn season_fields_chain_selectors() {
    assert_eq!(
        RaiderIo::season_field(&["current", "season-tww-3", "season-tww-2"]),
        "mythic_plus_scores_by_season:current:season-tww-3:season-tww-2"
    );
}

// --- Warcraft Logs --------------------------------------------------------

async fn warcraft_logs(answer: fn(&str, &str) -> Value) -> (WarcraftLogs, Log) {
    let (base, log) = serve(token_route().route(
        "/graphql",
        post(move |headers: HeaderMap, body: Bytes| async move {
            let token = headers[header::AUTHORIZATION].to_str().unwrap().to_owned();
            let body: Value = serde_json::from_slice(&body).unwrap();
            let name = body["variables"]["name"].as_str().unwrap_or("").to_owned();
            axum::Json(answer(&token, &name))
        }),
    ))
    .await;
    let mut config = WarcraftLogsConfig::new(credentials());
    config.api_url = format!("{base}/graphql");
    config.token_url = format!("{base}/token");
    (WarcraftLogs::new(http(), config), log)
}

#[tokio::test]
async fn warcraft_logs_returns_rankings_as_json() {
    let (client, log) = warcraft_logs(|_, _| {
        json!({ "data": { "characterData": { "character": {
            "id": 77, "name": "Ünstable", "classID": 8, "hidden": false,
            "zoneRankings": { "bestPerformanceAverage": 99.1, "allStars": [] }
        }}}})
    })
    .await;

    let character = client
        .character_zone_rankings("Ünstable", "area-52", "us", None)
        .await
        .unwrap();

    assert_eq!(character.zone_rankings["bestPerformanceAverage"], 99.1);
    let log = log.lock().unwrap();
    let request: Value = serde_json::from_str(&log.last().unwrap().body).unwrap();
    assert_eq!(request["variables"]["serverRegion"], "US");
    assert_eq!(request["variables"]["zoneID"], Value::Null);
    assert!(request["query"].as_str().unwrap().contains("zoneRankings"));
}

#[tokio::test]
async fn warcraft_logs_reads_failures_out_of_200s() {
    let (client, _) = warcraft_logs(|_, name| match name {
        "nobody" => json!({ "data": { "characterData": { "character": null } } }),
        "greedy" => {
            json!({ "errors": [{ "message": "You have exceeded your points for this hour." }] })
        }
        _ => json!({ "errors": [{ "message": "Cannot query field \"bogus\"" }] }),
    })
    .await;
    let error = |name: &'static str| {
        let client = client.clone();
        async move {
            client
                .character_zone_rankings(name, "area-52", "us", None)
                .await
                .unwrap_err()
        }
    };

    assert!(matches!(error("nobody").await, ApiError::NotFound { .. }));
    assert!(matches!(
        error("greedy").await,
        ApiError::RateLimited { .. }
    ));
    let bad = error("typo").await;
    assert!(matches!(bad, ApiError::Rejected { .. }) && bad.to_string().contains("bogus"));
}

#[tokio::test]
async fn warcraft_logs_refreshes_a_token_it_rejects() {
    let (client, log) = warcraft_logs(|token, _| {
        if token == "Bearer token-1" {
            json!({ "errors": [{ "message": "Unauthenticated." }] })
        } else {
            json!({ "data": { "rateLimitData": {
                "limitPerHour": 3600, "pointsSpentThisHour": 12.5, "pointsResetIn": 1800 } } })
        }
    })
    .await;

    let limit = client.rate_limit().await.unwrap();

    assert_eq!(limit.limit_per_hour, 3600);
    assert_eq!(
        log.lock()
            .unwrap()
            .iter()
            .filter(|s| s.path == "/token")
            .count(),
        2
    );
}

// --- wowaudit -------------------------------------------------------------

#[tokio::test]
async fn wow_audit_sends_the_bare_team_key() {
    let (base, log) = serve(Router::new().route(
        "/characters",
        get(|headers: HeaderMap, _: Query<HashMap<String, String>>| async move {
            if headers[header::AUTHORIZATION] != "team-key" {
                return status(401, json!({ "error": "Unauthorized" }));
            }
            axum::Json(json!([
                { "id": 1, "name": "Ünstable", "realm": "Area 52", "class": "Mage", "role": "Ranged" },
                { "id": 2, "name": "Alt", "realm": null, "class": null, "role": null }
            ]))
            .into_response()
        }),
    ))
    .await;
    let client = WowAudit::new(http(), WowAuditConfig { base_url: base });

    let roster = client
        .characters(&TeamKey::new(" team-key ").unwrap())
        .await
        .unwrap();
    let refused = client
        .characters(&TeamKey::new("wrong").unwrap())
        .await
        .unwrap_err();

    assert_eq!(roster.len(), 2);
    assert_eq!(roster[0].role.as_deref(), Some("Ranged"));
    assert!(roster[1].realm.is_none());
    assert!(matches!(refused, ApiError::Unauthorized { .. }));
    assert_eq!(
        log.lock().unwrap()[0].auth.as_deref(),
        Some("team-key"),
        "no Bearer prefix"
    );
}

#[test]
fn secrets_stay_out_of_debug_output() {
    assert!(TeamKey::new("").is_none());
    assert!(!format!("{:?}", TeamKey::new("team-key").unwrap()).contains("team-key"));
    assert!(!format!("{:?}", credentials()).contains("app-secret"));
}
