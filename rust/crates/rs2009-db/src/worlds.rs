//! World registration/heartbeat (`worlds` table) — mirrors upstream's
//! `worlds` rows (revision 530, world 1 at 127.0.0.1 country 22).

use super::{Db, DbError};

/// A world row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldRegistration {
    pub id: u16,
    pub revision: u32,
    pub activity: String,
    pub country: i64,
    pub address: String,
    pub members: bool,
    pub players: u32,
}

/// Registers (or refreshes) this server's world row.
pub fn register_world(db: &Db, reg: &WorldRegistration) -> Result<(), DbError> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO worlds (id, revision, activity, country, flag, address, members, players, last_seen)
             VALUES (?1, ?2, ?3, ?4, '', ?5, ?6, ?7, unixepoch())
             ON CONFLICT(id) DO UPDATE SET
               revision = excluded.revision,
               activity = excluded.activity,
               country = excluded.country,
               address = excluded.address,
               members = excluded.members,
               players = excluded.players,
               last_seen = excluded.last_seen",
            rusqlite::params![
                reg.id as i64,
                reg.revision as i64,
                reg.activity,
                reg.country,
                reg.address,
                reg.members as i64,
                reg.players as i64
            ],
        )?;
        Ok(())
    })
}

/// Lists all registered worlds.
pub fn list_worlds(db: &Db) -> Result<Vec<WorldRegistration>, DbError> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, revision, activity, country, address, members, players
             FROM worlds ORDER BY id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(WorldRegistration {
                    id: r.get::<_, i64>(0)? as u16,
                    revision: r.get::<_, i64>(1)? as u32,
                    activity: r.get(2)?,
                    country: r.get(3)?,
                    address: r.get(4)?,
                    members: r.get::<_, i64>(5)? != 0,
                    players: r.get::<_, i64>(6)? as u32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// Updates the live player count (heartbeat).
pub fn update_player_count(db: &Db, world_id: u16, players: u32) -> Result<(), DbError> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE worlds SET players = ?1, last_seen = unixepoch() WHERE id = ?2",
            rusqlite::params![players as i64, world_id as i64],
        )?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;

    #[test]
    fn seeded_world_is_upsertable() {
        let db = Db::open_in_memory().unwrap();
        let worlds = list_worlds(&db).unwrap();
        assert_eq!(worlds.len(), 1);
        assert_eq!(worlds[0].id, 1);
        assert_eq!(worlds[0].country, 22);
        assert_eq!(worlds[0].revision, 530);
        assert_eq!(worlds[0].address, "127.0.0.1");

        let mut reg = worlds[0].clone();
        reg.players = 3;
        register_world(&db, &reg).unwrap();
        let worlds = list_worlds(&db).unwrap();
        assert_eq!(worlds.len(), 1, "upsert, not duplicate");
        assert_eq!(worlds[0].players, 3);

        update_player_count(&db, 1, 7).unwrap();
        assert_eq!(list_worlds(&db).unwrap()[0].players, 7);
    }

    #[test]
    fn second_world_registers() {
        let db = Db::open_in_memory().unwrap();
        register_world(
            &db,
            &WorldRegistration {
                id: 2,
                revision: 530,
                activity: "PvP".into(),
                country: 22,
                address: "127.0.0.1".into(),
                members: false,
                players: 0,
            },
        )
        .unwrap();
        assert_eq!(list_worlds(&db).unwrap().len(), 2);
    }
}
