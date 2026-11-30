use std::collections::HashMap;

use diesel::dsl::count_star;
use diesel::prelude::*;

use crate::schema::teams;

/// Number of teams per guild id. Guilds with no teams are absent.
pub fn count_by_guild(conn: &mut SqliteConnection) -> QueryResult<HashMap<i64, i64>> {
    let rows: Vec<(i64, i64)> = teams::table
        .group_by(teams::guild_id)
        .select((teams::guild_id, count_star()))
        .load(conn)?;
    Ok(rows.into_iter().collect())
}
