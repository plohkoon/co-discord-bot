use std::collections::HashMap;

use diesel::dsl::count_star;
use diesel::prelude::*;

use super::ApplicationQuestion;
use crate::schema::application_questions;

/// Number of questions per team in the guild. Teams with none are absent.
pub fn count_by_team(conn: &mut SqliteConnection, guild_id: i64) -> QueryResult<HashMap<i32, i64>> {
    let rows: Vec<(i32, i64)> = application_questions::table
        .filter(application_questions::guild_id.eq(guild_id))
        .group_by(application_questions::team_id)
        .select((application_questions::team_id, count_star()))
        .load(conn)?;
    Ok(rows.into_iter().collect())
}

/// A team's questions in the order applicants see them.
pub fn for_team(
    conn: &mut SqliteConnection,
    guild_id: i64,
    team_id: i32,
) -> QueryResult<Vec<ApplicationQuestion>> {
    application_questions::table
        .filter(application_questions::guild_id.eq(guild_id))
        .filter(application_questions::team_id.eq(team_id))
        .order((
            application_questions::position.asc(),
            application_questions::id.asc(),
        ))
        .select(ApplicationQuestion::as_select())
        .load(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::questions::QuestionStyle;
    use crate::testing::{self, fixtures};

    #[test]
    fn lists_in_position_order_and_counts_per_team() {
        let mut conn = testing::connection();
        fixtures::guild(&mut conn, 1, "One");
        let team = fixtures::team(&mut conn, 1, "Mythic");
        let other = fixtures::team(&mut conn, 1, "Heroic");
        let second = fixtures::question(&mut conn, team, "second", 2);
        let first = fixtures::question(&mut conn, team, "first", 1);
        fixtures::question(&mut conn, other, "only", 0);
        diesel::update(application_questions::table.find(second))
            .set(application_questions::style.eq(QuestionStyle::YesNo))
            .execute(&mut conn)
            .unwrap();

        let questions = for_team(&mut conn, 1, team).unwrap();
        let ids: Vec<_> = questions.iter().map(|q| q.id).collect();
        assert_eq!(ids, [first, second]);
        assert_eq!(questions[1].style, QuestionStyle::YesNo);

        assert_eq!(
            count_by_team(&mut conn, 1).unwrap(),
            HashMap::from([(team, 2), (other, 1)])
        );
        assert!(count_by_team(&mut conn, 2).unwrap().is_empty());
    }
}
