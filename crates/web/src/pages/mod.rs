//! Page handlers and the props they hand to React.
//!
//! **No authentication yet** (Phase 3): every page renders what a user with
//! Manage Server would see, minus the forms. The server binds to localhost
//! by default (`BIND_ADDRESS`) until login exists.
//!
//! Prop structs derive `TS`, so `just types` writes matching TypeScript to
//! `frontend/src/types/generated`. Discord snowflakes cross as strings (they
//! exceed `Number.MAX_SAFE_INTEGER`) and timestamps as ISO 8601 UTC.

mod dashboard;
mod guilds;
mod teams;

use axum::Router;
use axum::routing::get;
use chrono::{NaiveDateTime, SecondsFormat};
use co_core::guilds::Guild;
use serde::Serialize;
use ts_rs::TS;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(dashboard::index))
        .route("/guilds/{id}", get(guilds::show))
        .route("/guilds/{guild_id}/teams/{id}", get(teams::show))
}

/// Enough of a guild to title a page and link back to it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GuildRef {
    pub id: String,
    pub name: String,
}

impl From<&Guild> for GuildRef {
    fn from(guild: &Guild) -> Self {
        Self {
            id: guild.id.to_string(),
            name: guild.name.clone(),
        }
    }
}

/// What a guild-scoped page's database work found. Decided inside the
/// blocking database closure, acted on after it.
enum Lookup<T> {
    /// No such guild, or the bot was removed from it: back to the dashboard.
    NoGuild,
    /// The guild is fine but the record isn't in it: 404.
    Missing,
    Found(T),
}

/// Rails stores UTC without a zone; say so on the way out.
fn iso8601(at: NaiveDateTime) -> String {
    at.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Rails' `.presence`: blank text is no text. Rails leaves optional text
/// columns as `""` as often as `NULL`, and its views treat both as absent;
/// props make that `null`, so pages only have one case to handle.
fn presence(text: Option<String>) -> Option<String> {
    text.filter(|t| !t.trim().is_empty())
}

/// Row counts come back as `i64`; props carry `u32` so TypeScript sees a
/// `number`, not a `bigint`.
fn count(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use co_core::memberships::MembershipStatus;
    use co_core::testing::{self, fixtures};
    use diesel::prelude::*;
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::{AppState, router};

    const GUILD: i64 = 1234567890123456789;
    const OTHER_GUILD: i64 = 2;
    const REMOVED_GUILD: i64 = 3;

    struct Seeded {
        state: AppState,
        _dir: tempfile::TempDir,
        team: i32,
        other_team: i32,
    }

    async fn seeded() -> Seeded {
        let (db, dir) = testing::database();
        let (team, other_team) = db
            .run(|conn| {
                fixtures::guild(conn, GUILD, "Raid Night");
                fixtures::guild(conn, OTHER_GUILD, "Another Server");
                fixtures::guild(conn, REMOVED_GUILD, "Kicked");
                diesel::sql_query(format!(
                    "UPDATE guilds SET removed_at = updated_at WHERE id = {REMOVED_GUILD}"
                ))
                .execute(conn)?;

                let team = fixtures::team(conn, GUILD, "Mythic");
                diesel::sql_query(format!(
                    "UPDATE teams SET description = 'Push <:pepe:42>', recruiting = 0, progression = '  ',
                       closed_message = '{{team}} is full' WHERE id = {team}"
                ))
                .execute(conn)?;
                let pending = fixtures::membership(conn, team, 10, MembershipStatus::Pending);
                fixtures::membership(conn, team, 11, MembershipStatus::Active);
                fixtures::application(conn, pending);
                fixtures::question(conn, team, "handle", 0);
                let category = fixtures::category(conn, GUILD, "PvE", 0);
                diesel::sql_query(format!(
                    "UPDATE teams SET team_category_id = {category} WHERE id = {team}"
                ))
                .execute(conn)?;

                let other_team = fixtures::team(conn, OTHER_GUILD, "Not yours");
                Ok((team, other_team))
            })
            .await
            .unwrap();
        Seeded {
            state: AppState::new(db, crate::tests::assets()),
            _dir: dir,
            team,
            other_team,
        }
    }

    async fn visit(state: &AppState, uri: &str) -> (StatusCode, Option<String>, Value) {
        let response = router(state.clone())
            .oneshot(
                Request::get(uri)
                    .header("x-inertia", "true")
                    .header("x-inertia-version", "test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let location = response
            .headers()
            .get(header::LOCATION)
            .map(|v| v.to_str().unwrap().to_owned());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let page = serde_json::from_slice(&body).unwrap_or(Value::Null);
        (status, location, page)
    }

    #[tokio::test]
    async fn dashboard_splits_installed_and_removed_guilds() {
        let s = seeded().await;
        let (status, _, page) = visit(&s.state, "/").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(page["component"], "Dashboard");
        assert_eq!(
            page["props"]["guilds"],
            json!([
                { "id": OTHER_GUILD.to_string(), "name": "Another Server" },
                { "id": GUILD.to_string(), "name": "Raid Night" },
            ])
        );
        assert_eq!(page["props"]["removedGuilds"][0]["name"], "Kicked");
    }

    #[tokio::test]
    async fn guild_page_lists_teams_with_counts() {
        let s = seeded().await;
        let (status, _, page) = visit(&s.state, &format!("/guilds/{GUILD}")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(page["component"], "Guilds/Show");
        assert_eq!(page["props"]["guild"]["id"], GUILD.to_string());
        assert_eq!(
            page["props"]["teams"],
            json!([{
                "id": s.team, "name": "Mythic", "description": "Push <:pepe:42>",
                "activeCount": 1, "pendingCount": 1, "questionCount": 1,
            }])
        );
        assert_eq!(page["props"]["categories"][0]["name"], "PvE");
    }

    #[tokio::test]
    async fn unknown_and_removed_guilds_go_back_to_the_dashboard() {
        let s = seeded().await;
        for uri in [
            format!("/guilds/{REMOVED_GUILD}"),
            "/guilds/999".to_owned(),
            "/guilds/not-a-number".to_owned(),
            format!("/guilds/{REMOVED_GUILD}/teams/1"),
        ] {
            let (status, location, _) = visit(&s.state, &uri).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "{uri}");
            assert_eq!(location.as_deref(), Some("/"), "{uri}");
        }
    }

    #[tokio::test]
    async fn team_page_shows_details_members_and_questions() {
        let s = seeded().await;
        let (status, _, page) = visit(&s.state, &format!("/guilds/{GUILD}/teams/{}", s.team)).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(page["component"], "Teams/Show");
        let props = &page["props"];
        assert_eq!(props["team"]["category"], "PvE");
        assert_eq!(props["team"]["game"], "World of Warcraft (Retail)");
        assert_eq!(props["team"]["recruiting"], false);
        assert_eq!(props["team"]["closedMessage"], "Mythic is full");
        assert_eq!(props["team"]["progression"], Value::Null, "blank text is absent");
        assert_eq!(
            props["counts"],
            json!({ "active": 1, "pending": 1, "archived": 0 })
        );
        let statuses: Vec<_> = props["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                (
                    m["status"].as_str().unwrap(),
                    m["applicationCount"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(statuses, [("pending", 1), ("active", 0)]);
        assert!(
            props["members"][0]["updatedAt"]
                .as_str()
                .unwrap()
                .ends_with('Z')
        );
        assert_eq!(props["questions"][0]["style"], "short");
        assert_eq!(props["maxQuestions"], 5);
    }

    #[tokio::test]
    async fn another_guilds_team_is_not_found() {
        let s = seeded().await;
        for uri in [
            format!("/guilds/{GUILD}/teams/{}", s.other_team),
            format!("/guilds/{GUILD}/teams/9999"),
            format!("/guilds/{GUILD}/teams/abc"),
        ] {
            let (status, _, _) = visit(&s.state, &uri).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        }
        // The team is reachable through its own guild.
        let (status, _, _) = visit(
            &s.state,
            &format!("/guilds/{OTHER_GUILD}/teams/{}", s.other_team),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
}
