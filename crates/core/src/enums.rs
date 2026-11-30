//! Rails `enum` columns: integers in the database, named variants in code.

/// Declares an enum stored as an integer column, with the Diesel conversions
/// both ways. Each variant names the integer Rails stores for it, so the
/// mapping lives in one place and can't drift from its position in the list.
/// An integer outside the list is a decoding error rather than a guess.
macro_rules! integer_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident in $column:literal {
            $($(#[$variant_meta:meta])* $variant:ident = $value:literal),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, diesel::FromSqlRow, diesel::AsExpression)]
        #[diesel(sql_type = diesel::sql_types::Integer)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant = $value),+
        }

        impl diesel::deserialize::FromSql<diesel::sql_types::Integer, diesel::sqlite::Sqlite> for $name {
            fn from_sql(
                bytes: diesel::sqlite::SqliteValue<'_, '_, '_>,
            ) -> diesel::deserialize::Result<Self> {
                let value = <i32 as diesel::deserialize::FromSql<
                    diesel::sql_types::Integer,
                    diesel::sqlite::Sqlite,
                >>::from_sql(bytes)?;
                match value {
                    $($value => Ok(Self::$variant),)+
                    other => Err(format!("unknown {} value {other}", $column).into()),
                }
            }
        }

        impl diesel::serialize::ToSql<diesel::sql_types::Integer, diesel::sqlite::Sqlite> for $name {
            fn to_sql<'b>(
                &'b self,
                out: &mut diesel::serialize::Output<'b, '_, diesel::sqlite::Sqlite>,
            ) -> diesel::serialize::Result {
                out.set_value(*self as i32);
                Ok(diesel::serialize::IsNull::No)
            }
        }
    };
}

pub(crate) use integer_enum;
