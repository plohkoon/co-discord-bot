use diesel::prelude::*;

use super::Guild;
use crate::schema::guilds;

/// Guilds the bot is currently in, alphabetically.
pub fn installed(conn: &mut SqliteConnection) -> QueryResult<Vec<Guild>> {
    guilds::table
        .filter(guilds::removed_at.is_null())
        .order(guilds::name.asc())
        .select(Guild::as_select())
        .load(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn reads_rails_rows_including_full_width_snowflakes() {
        let mut conn = testing::connection();
        diesel::sql_query(
            "INSERT INTO guilds (id, name, created_at, updated_at, removed_at) VALUES
               (1234567890123456789, 'Zeta', '2026-11-17 11:00:00.123456', '2026-11-17 11:00:00.123456', NULL),
               (2, 'Alpha', '2026-11-17 11:00:00', '2026-11-17 11:00:00', NULL),
               (3, 'Kicked', '2026-11-17 11:00:00', '2026-11-17 11:00:00', '2026-11-18 09:30:00.5')",
        )
        .execute(&mut conn)
        .unwrap();

        let rows = installed(&mut conn).unwrap();

        let names: Vec<_> = rows.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Zeta"]);
        assert_eq!(rows[1].id, 1234567890123456789);
        assert_eq!(
            rows[1].created_at.and_utc().timestamp_subsec_micros(),
            123456
        );
        assert_eq!(rows[0].time_zone, "UTC", "Rails column default applies");
    }
}
