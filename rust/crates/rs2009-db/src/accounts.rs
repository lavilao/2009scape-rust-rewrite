//! Account management: creation, bcrypt authentication, auto-registration.
//!
//! Mirrors the original server's `use_auth` behavior:
//! * `use_auth = true`  → login must match an existing bcrypt-verified account.
//! * `use_auth = false` → singleplayer mode: unknown username auto-creates
//!   an account with the supplied password on first login.

use super::{Db, DbError};

/// bcrypt cost — upstream `$2a$12$` hashes (cost 12).
pub const BCRYPT_COST: u32 = 12;

/// Hashes a password with bcrypt at cost 12, emitting the upstream `$2a$`
/// prefix (the Rust crate defaults to `$2b$`; both verify identically, but
/// upstream `global.sql` accounts use `$2a$`).
pub fn hash_password(password: &str) -> Result<String, DbError> {
    let result = bcrypt::hash_with_result(password, BCRYPT_COST)
        .map_err(|e| DbError::Bcrypt(e.to_string()))?;
    Ok(result.format_for_version(bcrypt::Version::TwoA))
}

/// Account rights (upstream values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub enum Rights {
    Player = 0,
    Moderator = 1,
    Admin = 2,
}

/// Ironman mode (upstream values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub enum IronManMode {
    None = 0,
    IronMan = 1,
    UltimateIronMan = 2,
    HardcoreIronMan = 3,
}

/// One row of the `members` table (minus secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub uid: i64,
    pub username: String,
    pub rights: Rights,
    pub iron_man_mode: IronManMode,
}

/// Outcome of an authentication attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthOutcome {
    /// Login accepted.
    Ok(Account),
    /// `use_auth = true` and the username does not exist.
    NoSuchUser,
    /// Password mismatch.
    BadPassword,
}

/// Result of `login_or_create`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginResult {
    LoggedIn(Account),
    Failed(AuthOutcome),
    /// Account was auto-created because `use_auth = false` and the username
    /// was unknown; the caller may want to log this.
    AutoCreated(Account),
}

impl std::fmt::Display for AuthOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthOutcome::Ok(_) => write!(f, "ok"),
            AuthOutcome::NoSuchUser => write!(f, "no such user"),
            AuthOutcome::BadPassword => write!(f, "bad password"),
        }
    }
}

/// Creates an account with a bcrypt-hashed password (cost 12).
pub fn create_account(
    db: &Db,
    username: &str,
    password: &str,
    rights: Rights,
    ironman: IronManMode,
) -> Result<Account, DbError> {
    let hash = hash_password(password)?;
    let uid = db.with_conn(|conn| {
        let inserted = conn.execute(
            "INSERT INTO members (username, password, rights, ironManMode) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![username, hash, rights as i64, ironman as i64],
        );
        match inserted {
            Ok(_) => Ok(conn.last_insert_rowid()),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(DbError::AccountExists(username.to_string()))
            }
            Err(e) => Err(e.into()),
        }
    })?;
    db.with_conn(|conn| {
        conn.execute("INSERT OR IGNORE INTO highscores (UID) VALUES (?1)", [uid])?;
        Ok(())
    })?;
    Ok(Account {
        uid,
        username: username.to_string(),
        rights,
        iron_man_mode: ironman,
    })
}

/// Authenticates against an existing account.
pub fn verify_login(db: &Db, username: &str, password: &str) -> Result<AuthOutcome, DbError> {
    let row: Option<(i64, String, i64, i64)> = db.with_conn(|conn| {
        conn.query_row(
            "SELECT UID, password, rights, ironManMode FROM members WHERE username = ?1",
            [username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(Into::into)
    })?;
    let Some((uid, hash, rights, ironman)) = row else {
        return Ok(AuthOutcome::NoSuchUser);
    };
    if bcrypt::verify(password, &hash).map_err(|e| DbError::Bcrypt(e.to_string()))? {
        Ok(AuthOutcome::Ok(Account {
            uid,
            username: username.to_string(),
            rights: rights_to_enum(rights),
            iron_man_mode: ironman_to_enum(ironman),
        }))
    } else {
        Ok(AuthOutcome::BadPassword)
    }
}

/// The login path used by the server:
/// * `use_auth = true` → strict verification.
/// * `use_auth = false` → auto-create unknown users (singleplayer offline).
pub fn login_or_create(
    db: &Db,
    username: &str,
    password: &str,
    use_auth: bool,
) -> Result<LoginResult, DbError> {
    match verify_login(db, username, password)? {
        AuthOutcome::Ok(account) => Ok(LoginResult::LoggedIn(account)),
        AuthOutcome::BadPassword => Ok(LoginResult::Failed(AuthOutcome::BadPassword)),
        AuthOutcome::NoSuchUser if use_auth => Ok(LoginResult::Failed(AuthOutcome::NoSuchUser)),
        AuthOutcome::NoSuchUser => {
            let account =
                create_account(db, username, password, Rights::Player, IronManMode::None)?;
            Ok(LoginResult::AutoCreated(account))
        }
    }
}

/// Records a login timestamp.
pub fn touch_last_login(db: &Db, uid: i64) -> Result<(), DbError> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE members SET last_login = unixepoch() WHERE UID = ?1",
            [uid],
        )?;
        Ok(())
    })
}

/// Updates an account's rights (launcher `grant-admin`).
/// Returns false when the account does not exist.
pub fn set_rights(db: &Db, username: &str, rights: Rights) -> Result<bool, DbError> {
    db.with_conn(|conn| {
        let updated = conn.execute(
            "UPDATE members SET rights = ?1 WHERE username = ?2",
            rusqlite::params![rights as i64, username],
        )?;
        Ok(updated > 0)
    })
}

fn rights_to_enum(v: i64) -> Rights {
    match v {
        1 => Rights::Moderator,
        2 => Rights::Admin,
        _ => Rights::Player,
    }
}

fn ironman_to_enum(v: i64) -> IronManMode {
    match v {
        1 => IronManMode::IronMan,
        2 => IronManMode::UltimateIronMan,
        3 => IronManMode::HardcoreIronMan,
        _ => IronManMode::None,
    }
}

// rusqlite OptionalExtension
use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;

    #[test]
    fn create_then_verify_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "player1", "hunter2", Rights::Player, IronManMode::None).unwrap();
        assert!(matches!(
            verify_login(&db, "player1", "hunter2").unwrap(),
            AuthOutcome::Ok(_)
        ));
        assert!(matches!(
            verify_login(&db, "player1", "wrong").unwrap(),
            AuthOutcome::BadPassword
        ));
        assert!(matches!(
            verify_login(&db, "ghost", "x").unwrap(),
            AuthOutcome::NoSuchUser
        ));
        assert_eq!(account.uid, 2); // uid 1 is the seeded 2009Scape admin
    }

    #[test]
    fn usernames_are_case_insensitive_unique() {
        let db = Db::open_in_memory().unwrap();
        create_account(&db, "Alice", "pw", Rights::Player, IronManMode::None).unwrap();
        assert!(create_account(&db, "alice", "pw", Rights::Player, IronManMode::None).is_err());
        assert!(matches!(
            verify_login(&db, "ALICE", "pw").unwrap(),
            AuthOutcome::Ok(_)
        ));
    }

    #[test]
    fn bcrypt_hashes_use_cost_12() {
        let db = Db::open_in_memory().unwrap();
        create_account(&db, "costcheck", "pw", Rights::Player, IronManMode::None).unwrap();
        let hash: String = db
            .with_conn(|c| {
                Ok(c.query_row(
                    "SELECT password FROM members WHERE username = 'costcheck'",
                    [],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert!(hash.starts_with("$2a$12$"));
    }

    #[test]
    fn use_auth_false_autocreates() {
        let db = Db::open_in_memory().unwrap();
        let result = login_or_create(&db, "newbie", "pw", false).unwrap();
        assert!(matches!(result, LoginResult::AutoCreated(_)));
        // second login with same password -> logged in
        let result = login_or_create(&db, "newbie", "pw", false).unwrap();
        assert!(matches!(result, LoginResult::LoggedIn(_)));
        // wrong password -> failed
        let result = login_or_create(&db, "newbie", "nope", false).unwrap();
        assert!(matches!(
            result,
            LoginResult::Failed(AuthOutcome::BadPassword)
        ));
    }

    #[test]
    fn use_auth_true_rejects_unknown() {
        let db = Db::open_in_memory().unwrap();
        let result = login_or_create(&db, "ghost", "pw", true).unwrap();
        assert!(matches!(
            result,
            LoginResult::Failed(AuthOutcome::NoSuchUser)
        ));
    }

    #[test]
    fn seeded_admin_verifies() {
        let db = Db::open_in_memory().unwrap();
        let result = login_or_create(&db, "2009Scape", "2009scape", true).unwrap();
        match result {
            LoginResult::LoggedIn(a) => assert_eq!(a.rights, Rights::Admin),
            other => panic!("expected admin login, got {other:?}"),
        }
    }
}
