//! Every query takes the guild id and filters on it: Rails gets that from
//! `acts_as_tenant`, here it's explicit, so a team id from one guild can never
//! reach another guild's page.

use diesel::prelude::*;

use super::Team;
use crate::schema::teams;

#[diesel::declare_sql_function]
extern "SQL" {
    fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text;
}

/// A guild's teams in display order (Rails' `Team.recruiting_first`):
/// recruiting teams first, then by position, case-insensitive name, and id.
pub fn recruiting_first(conn: &mut SqliteConnection, guild_id: i64) -> QueryResult<Vec<Team>> {
    teams::table
        .filter(teams::guild_id.eq(guild_id))
        .order((
            teams::recruiting.desc(),
            teams::position.asc(),
            lower(teams::name).asc(),
            teams::id.asc(),
        ))
        .select(Team::as_select())
        .load(conn)
}

/// One of this guild's teams. `None` for a team in another guild.
pub fn find(conn: &mut SqliteConnection, guild_id: i64, id: i32) -> QueryResult<Option<Team>> {
    teams::table
        .filter(teams::guild_id.eq(guild_id))
        .find(id)
        .select(Team::as_select())
        .first(conn)
        .optional()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, fixtures};

    #[test]
    fn recruiting_teams_come_first_then_position_then_name() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        fixtures::guild(&mut conn, 2, "Two");
        let closed = fixtures::team(&mut conn, 1, "Aardvark");
        let late = fixtures::team(&mut conn, 1, "Zebra");
        let b = fixtures::team(&mut conn, 1, "beta");
        let a = fixtures::team(&mut conn, 1, "Alpha");
        fixtures::team(&mut conn, 2, "Elsewhere");
        diesel::update(teams::table.find(closed))
            .set(teams::recruiting.eq(false))
            .execute(&mut conn)
            .unwrap();
        diesel::update(teams::table.find(late))
            .set(teams::position.eq(5))
            .execute(&mut conn)
            .unwrap();

        let ids: Vec<_> = recruiting_first(&mut conn, 1)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();

        assert_eq!(ids, [a, b, late, closed]);
    }

    #[test]
    fn find_is_scoped_to_the_guild() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        fixtures::guild(&mut conn, 2, "Two");
        let team = fixtures::team(&mut conn, 1, "Mythic");

        assert!(find(&mut conn, 1, team).unwrap().is_some());
        assert!(find(&mut conn, 2, team).unwrap().is_none());
    }
}
