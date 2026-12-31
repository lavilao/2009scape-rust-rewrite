//! SQLite schema — port of the original MariaDB `global.sql`, column names
//! preserved. Types map MariaDB→SQLite: BIGINT/AUTO_INCREMENT → INTEGER
//! PRIMARY KEY AUTOINCREMENT, LONGTEXT → TEXT.

use super::{accounts::hash_password, DbError};

/// SQLite schema — port of the original MariaDB `global.sql`.
pub const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS members (
    UID          INTEGER PRIMARY KEY AUTOINCREMENT,
    username     TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password     TEXT NOT NULL,                -- bcrypt $2a$12$...
    rights       INTEGER NOT NULL DEFAULT 0,   -- 0 player, 1 mod, 2 admin
    ironManMode  INTEGER NOT NULL DEFAULT 0,   -- 0 none, 1 IM, 2 UIM, 3 HCIM
    bank         TEXT,                          -- longtext JSON
    inventory    TEXT,                          -- longtext JSON
    equipment    TEXT,                          -- longtext JSON
    ge           TEXT,                          -- longtext JSON (legacy blob)
    creation     INTEGER NOT NULL DEFAULT (unixepoch()),
    last_login   INTEGER
);

CREATE TABLE IF NOT EXISTS highscores (
    UID         INTEGER PRIMARY KEY REFERENCES members(UID) ON DELETE CASCADE,
    total_level INTEGER NOT NULL DEFAULT 0,
    total_xp    INTEGER NOT NULL DEFAULT 0,
    xp_0        INTEGER NOT NULL DEFAULT 0,
    xp_1        INTEGER NOT NULL DEFAULT 0,
    xp_2        INTEGER NOT NULL DEFAULT 0,
    xp_3        INTEGER NOT NULL DEFAULT 0,
    xp_4        INTEGER NOT NULL DEFAULT 0,
    xp_5        INTEGER NOT NULL DEFAULT 0,
    xp_6        INTEGER NOT NULL DEFAULT 0,
    xp_7        INTEGER NOT NULL DEFAULT 0,
    xp_8        INTEGER NOT NULL DEFAULT 0,
    xp_9        INTEGER NOT NULL DEFAULT 0,
    xp_10       INTEGER NOT NULL DEFAULT 0,
    xp_11       INTEGER NOT NULL DEFAULT 0,
    xp_12       INTEGER NOT NULL DEFAULT 0,
    xp_13       INTEGER NOT NULL DEFAULT 0,
    xp_14       INTEGER NOT NULL DEFAULT 0,
    xp_15       INTEGER NOT NULL DEFAULT 0,
    xp_16       INTEGER NOT NULL DEFAULT 0,
    xp_17       INTEGER NOT NULL DEFAULT 0,
    xp_18       INTEGER NOT NULL DEFAULT 0,
    xp_19       INTEGER NOT NULL DEFAULT 0,
    xp_20       INTEGER NOT NULL DEFAULT 0,
    xp_21       INTEGER NOT NULL DEFAULT 0,
    xp_22       INTEGER NOT NULL DEFAULT 0,
    xp_23       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS worlds (
    id        INTEGER PRIMARY KEY,           -- world number
    revision  INTEGER NOT NULL DEFAULT 530,
    activity  TEXT NOT NULL DEFAULT '',
    country   INTEGER NOT NULL DEFAULT 22,
    flag      TEXT NOT NULL DEFAULT '',
    address   TEXT NOT NULL DEFAULT '127.0.0.1',
    members   INTEGER NOT NULL DEFAULT 1,
    players   INTEGER NOT NULL DEFAULT 0,
    last_seen INTEGER
);

CREATE TABLE IF NOT EXISTS ge_offers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    UID         INTEGER NOT NULL REFERENCES members(UID) ON DELETE CASCADE,
    item_id     INTEGER NOT NULL,
    side        INTEGER NOT NULL,              -- 0 buy, 1 sell
    amount      INTEGER NOT NULL,
    unit_price  INTEGER NOT NULL,
    filled      INTEGER NOT NULL DEFAULT 0,
    state       INTEGER NOT NULL DEFAULT 0,    -- GeOfferState
    created     INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS idx_ge_offers_item ON ge_offers(item_id, side, unit_price);
CREATE INDEX IF NOT EXISTS idx_ge_offers_uid  ON ge_offers(UID);

-- Only orders with escrow occupy a slot. Historical orders remain read-only.
CREATE TABLE IF NOT EXISTS ge_slots (
    UID INTEGER NOT NULL REFERENCES members(UID) ON DELETE CASCADE,
    slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 5),
    offer INTEGER NOT NULL UNIQUE REFERENCES ge_offers(id) ON DELETE CASCADE,
    items INTEGER NOT NULL CHECK(items >= 0),
    coins INTEGER NOT NULL CHECK(coins >= 0),
    PRIMARY KEY(UID, slot)
);
"#;

/// Seeds upstream defaults: the `2009Scape` admin account and world 1.
///
/// Note (honesty): the upstream global.sql ships a fixed bcrypt hash for the
/// seeded admin account; we cannot reproduce those exact bytes, so we hash
/// the documented default password `2009scape` at cost 12 at seed time. The
/// launcher prints this default on first run.
pub fn seed(conn: &rusqlite::Connection) -> Result<(), DbError> {
    // world 1: 127.0.0.1, country 22 (upstream seed row), revision 530
    conn.execute(
        "INSERT OR IGNORE INTO worlds (id, revision, activity, country, flag, address, members)
         VALUES (1, 530, '2009Scape Classic.', 22, '', '127.0.0.1', 1)",
        [],
    )?;

    // 2009Scape admin account (rights = 2), only when the table is fresh
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM members WHERE username = '2009Scape'",
        [],
        |r| r.get(0),
    )?;
    if exists == 0 {
        let hash = hash_password("2009scape")?;
        conn.execute(
            "INSERT INTO members (username, password, rights, ironManMode)
             VALUES ('2009Scape', ?1, 2, 0)",
            rusqlite::params![hash],
        )?;
        let uid: i64 = conn.last_insert_rowid();
        conn.execute("INSERT OR IGNORE INTO highscores (UID) VALUES (?1)", [uid])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn schema_applies_cleanly() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        seed(&conn).unwrap();
        // re-run both: idempotent
        conn.execute_batch(SCHEMA_SQL).unwrap();
        seed(&conn).unwrap();
    }

    #[test]
    fn seeds_admin_account_and_world() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        seed(&conn).unwrap();
        let (rights,): (i64,) = conn
            .query_row(
                "SELECT rights FROM members WHERE username = '2009Scape'",
                [],
                |r| Ok((r.get(0)?,)),
            )
            .unwrap();
        assert_eq!(rights, 2);
        let (country, revision): (i64, i64) = conn
            .query_row(
                "SELECT country, revision FROM worlds WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(country, 22);
        assert_eq!(revision, 530);
    }

    #[test]
    fn seeded_admin_password_is_documented_default() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        seed(&conn).unwrap();
        let hash: String = conn
            .query_row(
                "SELECT password FROM members WHERE username = '2009Scape'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            hash.starts_with("$2a$12$"),
            "bcrypt prefix expected, got {hash}"
        );
        assert!(bcrypt::verify("2009scape", &hash).unwrap());
    }
}
