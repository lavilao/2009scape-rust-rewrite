//! Embedded player/account database for the 2009Scape Rust rewrite.
//!
//! This is a faithful **SQLite port of the original MariaDB `global.sql`**
//! schema (column names preserved), so account/GE/world data stays
//! compatible in spirit with upstream while removing the mysqld dependency
//! for offline singleplayer play.
//!
//! Tables:
//! * `members` — accounts (bcrypt `$2a$12$` passwords, rights, ironman mode,
//!   bank/inventory/equipment/ge JSON blobs)
//! * `highscores` — per-skill XP columns `xp_0..xp_23` (rev 530: 24 skills)
//! * `worlds` — registered worlds (revision 530)
//! * `ge_offers` — Grand Exchange offers (buy/sell, partial fills)
//!
//! Seeded on first init: the upstream `2009Scape` admin account
//! (rights = 2) and world 1 (127.0.0.1, country 22).

pub mod accounts;
pub mod construction;
pub mod exchange;
pub mod farming;
pub mod ge;
pub mod saves;
pub mod schema;
pub mod worlds;

pub use accounts::{AuthOutcome, LoginResult, BCRYPT_COST};
pub use ge::{GeOffer, GeOfferState, GeSide};
pub use saves::PlayerSave;
pub use worlds::WorldRegistration;

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("bcrypt error: {0}")]
    Bcrypt(String),
    #[error("account '{0}' already exists")]
    AccountExists(String),
    #[error("no such account '{0}'")]
    NoSuchAccount(String),
}

/// The embedded database. `Connection` is cheap to clone internally? No —
/// rusqlite `Connection` is not `Sync`, so we wrap it in a mutex for use
/// across tokio tasks; access patterns are tiny single-statement ops, so a
/// mutex is plenty for singleplayer.
#[derive(Debug)]
pub struct Db {
    conn: std::sync::Mutex<Connection>,
    path: PathBuf,
}

impl Db {
    /// Opens (and initializes) the database file at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let conn = Connection::open(path.as_ref())?;
        let db = Self {
            conn: std::sync::Mutex::new(conn),
            path: path.as_ref().to_path_buf(),
        };
        db.init_schema()?;
        Ok(db)
    }

    /// In-memory database (tests and ephemeral runs).
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: std::sync::Mutex::new(conn),
            path: PathBuf::from(":memory:"),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        f(&conn)
    }

    fn init_schema(&self) -> Result<(), DbError> {
        self.with_conn(|conn| {
            conn.execute_batch(schema::SCHEMA_SQL)?;
            schema::seed(conn)?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_seeds_in_memory() {
        let db = Db::open_in_memory().unwrap();
        let count: i64 = db
            .with_conn(|c| Ok(c.query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))?))
            .unwrap();
        assert!(count >= 1, "seeded 2009Scape account missing");
    }

    #[test]
    fn opens_file_db_and_is_idempotent() {
        let dir = std::env::temp_dir().join(format!("rs2009db-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.db");
        Db::open(&path).unwrap();
        Db::open(&path).unwrap(); // second open must not fail on seeds
        std::fs::remove_dir_all(&dir).ok();
    }
}
