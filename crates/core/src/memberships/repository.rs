use std::collections::HashMap;

use diesel::dsl::count_star;
use diesel::prelude::*;

use super::{MembershipStatus, TeamMembership};
use crate::schema::{team_applications, team_memberships};

/// How many memberships a team has in each status.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatusCounts {
    pub pending: i64,
    pub active: i64,
    pub archived: i64,
}

impl StatusCounts {
    fn add(&mut self, status: MembershipStatus, count: i64) {
        match status {
            MembershipStatus::Pending => self.pending += count,
            MembershipStatus::Active => self.active += count,
            MembershipStatus::Archived => self.archived += count,
        }
    }
}

/// Status counts for every team in the guild, in one query. Teams with no
/// memberships are absent.
pub fn counts_by_team(
    conn: &mut SqliteConnection,
    guild_id: i64,
) -> QueryResult<HashMap<i32, StatusCounts>> {
    let rows: Vec<(i32, MembershipStatus, i64)> = team_memberships::table
        .filter(team_memberships::guild_id.eq(guild_id))
        .group_by((team_memberships::team_id, team_memberships::status))
        .select((
            team_memberships::team_id,
            team_memberships::status,
            count_star(),
        ))
        .load(conn)?;

    let mut counts: HashMap<i32, StatusCounts> = HashMap::new();
    for (team_id, status, count) in rows {
        counts.entry(team_id).or_default().add(status, count);
    }
    Ok(counts)
}

/// A team's memberships: pending first, then active, then archived, most
/// recently updated first within each.
pub fn for_team(
    conn: &mut SqliteConnection,
    guild_id: i64,
    team_id: i32,
) -> QueryResult<Vec<TeamMembership>> {
    team_memberships::table
        .filter(team_memberships::guild_id.eq(guild_id))
        .filter(team_memberships::team_id.eq(team_id))
        // Pending, active, archived happen to be 0, 1, 2.
        .order((
            team_memberships::status.asc(),
            team_memberships::updated_at.desc(),
        ))
        .select(TeamMembership::as_select())
        .load(conn)
}

/// Number of applications per membership on a team. Memberships with none
/// (role holders swept in by a backfill) are absent.
pub fn application_counts(
    conn: &mut SqliteConnection,
    guild_id: i64,
    team_id: i32,
) -> QueryResult<HashMap<i32, i64>> {
    let rows: Vec<(i32, i64)> = team_applications::table
        .inner_join(team_memberships::table)
        .filter(team_applications::guild_id.eq(guild_id))
        .filter(team_memberships::team_id.eq(team_id))
        .group_by(team_applications::team_membership_id)
        .select((
            team_applications::team_membership_id.assume_not_null(),
            count_star(),
        ))
        .load(conn)?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, fixtures};

    #[test]
    fn counts_and_lists_are_per_team_and_ordered_by_status() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        let team = fixtures::team(&mut conn, 1, "Mythic");
        let other = fixtures::team(&mut conn, 1, "Heroic");
        let archived = fixtures::membership(&mut conn, team, 10, MembershipStatus::Archived);
        let active = fixtures::membership(&mut conn, team, 11, MembershipStatus::Active);
        let pending = fixtures::membership(&mut conn, team, 12, MembershipStatus::Pending);
        let active_too = fixtures::membership(&mut conn, team, 13, MembershipStatus::Active);
        fixtures::membership(&mut conn, other, 10, MembershipStatus::Active);
        fixtures::application(&mut conn, pending);
        fixtures::application(&mut conn, archived);
        fixtures::application(&mut conn, archived);

        let counts = counts_by_team(&mut conn, 1).unwrap();
        assert_eq!(
            counts[&team],
            StatusCounts {
                pending: 1,
                active: 2,
                archived: 1
            }
        );
        assert_eq!(counts[&other].active, 1);

        let ids: Vec<_> = for_team(&mut conn, 1, team)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        // The fixture stamps later rows with later updated_at.
        assert_eq!(ids, [pending, active_too, active, archived]);

        let apps = application_counts(&mut conn, 1, team).unwrap();
        assert_eq!(apps, HashMap::from([(pending, 1), (archived, 2)]));
    }

    #[test]
    fn an_unknown_status_is_an_error_not_a_guess() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        let team = fixtures::team(&mut conn, 1, "Mythic");
        let id = fixtures::membership(&mut conn, team, 10, MembershipStatus::Active);
        diesel::update(team_memberships::table.find(id))
            .set(team_memberships::status.eq(7))
            .execute(&mut conn)
            .unwrap();

        let err = for_team(&mut conn, 1, team).unwrap_err();
        assert!(
            format!("{err:?}").contains("team_memberships.status value 7"),
            "{err:?}"
        );
    }

    #[test]
    fn other_guilds_are_invisible() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        fixtures::guild(&mut conn, 2, "Two");
        let team = fixtures::team(&mut conn, 1, "Mythic");
        fixtures::membership(&mut conn, team, 10, MembershipStatus::Active);

        assert!(counts_by_team(&mut conn, 2).unwrap().is_empty());
        assert!(for_team(&mut conn, 2, team).unwrap().is_empty());
    }
}
