//! The guild's curated roster vocabularies: categories (directory section
//! headers) and team types (the "type" line). Teams pick from these lists;
//! nothing creates an entry implicitly.

use diesel::prelude::*;

use crate::schema::{team_categories, team_types};

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = team_categories, check_for_backend(diesel::sqlite::Sqlite))]
pub struct TeamCategory {
    pub id: i32,
    pub guild_id: i64,
    pub name: String,
    pub position: i32,
    /// Discord markdown shown under the category header on the roster.
    pub about: Option<String>,
    /// Opted in to team proposals. Only takes effect while the guild also has
    /// a proposals channel.
    pub proposals_enabled: bool,
}

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = team_types, check_for_backend(diesel::sqlite::Sqlite))]
pub struct TeamType {
    pub id: i32,
    pub guild_id: i64,
    pub name: String,
    pub position: i32,
}

/// The guild's categories in roster order.
pub fn categories(conn: &mut SqliteConnection, guild_id: i64) -> QueryResult<Vec<TeamCategory>> {
    team_categories::table
        .filter(team_categories::guild_id.eq(guild_id))
        .order((team_categories::position.asc(), team_categories::id.asc()))
        .select(TeamCategory::as_select())
        .load(conn)
}

/// The guild's team types in list order.
pub fn team_types(conn: &mut SqliteConnection, guild_id: i64) -> QueryResult<Vec<TeamType>> {
    team_types::table
        .filter(team_types::guild_id.eq(guild_id))
        .order((team_types::position.asc(), team_types::id.asc()))
        .select(TeamType::as_select())
        .load(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, fixtures};

    #[test]
    fn lists_are_per_guild_in_position_order() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        fixtures::guild(&mut conn, 2, "Two");
        let pvp = fixtures::category(&mut conn, 1, "PvP", 2);
        let pve = fixtures::category(&mut conn, 1, "PvE", 1);
        fixtures::category(&mut conn, 2, "Elsewhere", 0);
        let heroic = fixtures::team_type(&mut conn, 1, "Heroic Team", 0);

        let ids: Vec<_> = categories(&mut conn, 1)
            .unwrap()
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [pve, pvp]);
        let ids: Vec<_> = team_types(&mut conn, 1)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, [heroic]);
    }
}
