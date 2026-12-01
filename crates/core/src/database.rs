//! SQLite connection pool and the bridge from async code to Diesel's
//! synchronous connections.
//!
//! Diesel's SQLite connection blocks, so every query goes through
//! [`Database::run`], which checks a connection out of the pool on Tokio's
//! blocking thread pool. Never hold a pooled connection across an `.await`, and
//! never do network I/O inside the closure: a transaction held open while
//! waiting on Discord blocks every other writer, since SQLite has only one.

use std::time::Duration;

use diesel::SqliteConnection;
use diesel::connection::SimpleConnection;
use diesel::r2d2::{ConnectionManager, CustomizeConnection, Pool, PooledConnection};

pub type SqlitePool = Pool<ConnectionManager<SqliteConnection>>;
pub type Connection = PooledConnection<ConnectionManager<SqliteConnection>>;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("could not check out a database connection: {0}")]
    Pool(#[from] diesel::r2d2::PoolError),
    #[error(transparent)]
    Query(#[from] diesel::result::Error),
    #[error("database task panicked or was cancelled")]
    Task(#[from] tokio::task::JoinError),
}

#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// A file path, or a Rails-style `sqlite3:///abs/path` URL.
    pub url: String,
    /// SQLite serialises writers, so a big pool buys nothing but memory.
    pub pool_size: u32,
}

/// The shared handle to the application database. Cheap to clone.
#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub fn connect(config: &DatabaseConfig) -> Result<Self, diesel::r2d2::PoolError> {
        let path = sqlite_path(&config.url);
        let pool = Pool::builder()
            .max_size(config.pool_size)
            .connection_timeout(Duration::from_secs(5))
            .connection_customizer(Box::new(Pragmas))
            .build(ConnectionManager::<SqliteConnection>::new(path))?;
        Ok(Self { pool })
    }

    /// A pooled connection for synchronous startup work, such as running
    /// migrations before any subsystem starts. Everything else uses [`run`].
    ///
    /// [`run`]: Database::run
    pub fn connection(&self) -> Result<Connection, diesel::r2d2::PoolError> {
        self.pool.get()
    }

    /// Run `f` with a pooled connection on the blocking thread pool.
    ///
    /// Writes that read and then modify shared state should wrap their body in
    /// `conn.immediate_transaction(...)`: a deferred transaction that upgrades
    /// to a write lock part-way through can fail with `SQLITE_BUSY` regardless
    /// of the busy timeout.
    pub async fn run<T, F>(&self, f: F) -> Result<T, DbError>
    where
        T: Send + 'static,
        F: FnOnce(&mut SqliteConnection) -> diesel::QueryResult<T> + Send + 'static,
    {
        let pool = self.pool.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = pool.get()?;
            Ok(f(&mut conn)?)
        })
        .await?
    }
}

/// Accept the forms `DATABASE_URL` takes in this repo: a bare path, or the
/// Rails form (`sqlite3:///data/production.sqlite3` in fly.toml).
fn sqlite_path(url: &str) -> &str {
    url.strip_prefix("sqlite3://")
        .or_else(|| url.strip_prefix("sqlite://"))
        .unwrap_or(url)
}

/// Per-connection settings, applied to every connection the pool opens.
///
/// These follow Rails 8's SQLite defaults, except `mmap_size`: Rails maps up to
/// 128 MB of the file, which shows up as resident memory and would muddy the
/// memory comparison this project exists to make.
#[derive(Debug)]
struct Pragmas;

impl CustomizeConnection<SqliteConnection, diesel::r2d2::Error> for Pragmas {
    fn on_acquire(&self, conn: &mut SqliteConnection) -> Result<(), diesel::r2d2::Error> {
        // busy_timeout must come first: the pool opens connections in
        // parallel, and switching to WAL needs a lock another one may hold.
        conn.batch_execute(
            "PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA journal_size_limit = 67108864;",
        )
        .map_err(diesel::r2d2::Error::QueryError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diesel::Connection as _;
    use diesel::prelude::*;
    use diesel::sql_types::{BigInt, Text};

    #[derive(QueryableByName)]
    struct Pragma {
        #[diesel(sql_type = Text)]
        journal_mode: String,
    }

    #[derive(QueryableByName)]
    struct Flag {
        #[diesel(sql_type = BigInt)]
        foreign_keys: i64,
    }

    #[test]
    fn strips_rails_style_urls() {
        assert_eq!(
            sqlite_path("sqlite3:///data/production.sqlite3"),
            "/data/production.sqlite3"
        );
        assert_eq!(sqlite_path("storage/dev.sqlite3"), "storage/dev.sqlite3");
    }

    #[tokio::test]
    async fn every_connection_gets_the_pragmas() {
        let dir = tempfile::tempdir().unwrap();
        let url = dir
            .path()
            .join("test.sqlite3")
            .to_string_lossy()
            .into_owned();
        let db = Database::connect(&DatabaseConfig { url, pool_size: 2 }).unwrap();

        let (mode, fks) = db
            .run(|conn| {
                let mode = diesel::sql_query("PRAGMA journal_mode").get_result::<Pragma>(conn)?;
                let fks = diesel::sql_query("PRAGMA foreign_keys").get_result::<Flag>(conn)?;
                Ok((mode.journal_mode, fks.foreign_keys))
            })
            .await
            .unwrap();

        assert_eq!(mode, "wal");
        assert_eq!(fks, 1);
    }

    #[test]
    fn a_new_connection_waits_out_a_lock_instead_of_failing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("locked.sqlite3");
        let url = path.to_string_lossy().into_owned();

        let mut holder = SqliteConnection::establish(&url).unwrap();
        holder
            .batch_execute("CREATE TABLE t (x); BEGIN EXCLUSIVE; INSERT INTO t VALUES (1);")
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            holder.batch_execute("COMMIT").unwrap();
        });

        let mut conn = SqliteConnection::establish(&url).unwrap();
        let result = Pragmas.on_acquire(&mut conn);
        release.join().unwrap();

        assert!(result.is_ok(), "pragmas failed under a lock: {result:?}");
    }
}
