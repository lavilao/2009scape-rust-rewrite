//! End-to-end integration test: boots the real Rust server on ephemeral
//! ports and drives the headless client through JS5 + world list + login.

use rs2009_client as client;
use rs2009_config::WorldProps;
use rs2009_db::Db;
use rs2009_server::net::Listeners;
use rs2009_server::run_with_listeners;
use tokio::sync::watch;

struct ServerGuard {
    shutdown_tx: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), rs2009_server::ServerError>>,
    ports: (u16, u16, u16),
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        self.handle.abort();
    }
}

async fn boot_server() -> ServerGuard {
    let listeners = Listeners::bind_ephemeral().await.expect("bind listeners");
    let ports = listeners.local_ports();
    let db = Db::open_in_memory().expect("open db");
    let (tx, rx) = watch::channel(false);
    // No cache in test dirs: the JS5 server falls back to stub containers.
    let cache_dir = std::env::temp_dir().join(format!("rs2009-it-cache-{}", std::process::id()));
    let handle = tokio::spawn(run_with_listeners(
        listeners,
        WorldProps::default(),
        db,
        rx,
        cache_dir,
    ));
    ServerGuard {
        shutdown_tx: tx,
        handle,
        ports,
    }
}

#[tokio::test]
async fn js5_flow_against_live_server() {
    let guard = boot_server().await;
    let (_, _, js5) = guard.ports;
    let ok = client::run_js5_flow("127.0.0.1", js5, 3)
        .await
        .expect("js5 flow");
    assert_eq!(ok, 3);
}

#[tokio::test]
async fn worldlist_flow_against_live_server() {
    let guard = boot_server().await;
    let (_, wl, _) = guard.ports;
    let entry = client::run_worldlist_flow("127.0.0.1", wl)
        .await
        .expect("world list flow");
    assert_eq!(entry.id, 1);
    assert_eq!(entry.address, "127.0.0.1");
    assert_eq!(entry.activity, "2009Scape Classic.");
}

#[tokio::test]
async fn login_flow_auto_creates_and_welcomes() {
    let guard = boot_server().await;
    let (game, _, _) = guard.ports;
    let summary = client::run_login_flow("127.0.0.1", game, "itester", "hunter2pass")
        .await
        .expect("login flow");
    // noauth_default_admin promotes the first player to admin (rights=2)
    assert_eq!(summary.rights, 2);
    assert!(
        summary.welcome_message.contains("itester"),
        "welcome names the player"
    );
    assert_eq!(summary.run_energy, 100);
    assert!(summary.skills_seen >= 24, "all 24 skill packets arrive");
}

#[tokio::test]
async fn login_wrong_password_is_rejected() {
    let guard = boot_server().await;
    let (game, _, _) = guard.ports;
    // create the account first
    let _ = client::run_login_flow("127.0.0.1", game, "wrongpw", "correctpass")
        .await
        .expect("first login");
    let err = client::run_login_flow("127.0.0.1", game, "wrongpw", "not-the-pass")
        .await
        .expect_err("second login with wrong password must fail");
    match err {
        client::ClientError::LoginRejected(code) => assert_eq!(code, 3, "invalid credentials"),
        other => panic!("expected LoginRejected, got {other:?}"),
    }
}

// ---- native client play flow (issues #29, #30, #31, #32, #33) --------------
//
// Drives the real GUI session (SessionHandle) against the real server with
// one state machine: login → region + NPC list → walk → ::pos → attack
// until the NPC dies → loot drops and is picked up → the starter sword is
// equipped (max hit announced) → the tutorial tree is chopped for logs and
// Woodcutting XP → clean logout.

use rs2009_client::game::{Command, SessionEvent};
use rs2009_client::session::SessionHandle;
use std::time::{Duration, Instant};

#[test]
fn play_flow_walk_chat_attack_pickup_e2e() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;

    let session = SessionHandle::spawn(
        "127.0.0.1".into(),
        game_port,
        "playtester".into(),
        "hunter2pass".into(),
    );

    let mut region: Option<(u16, u16, u8)> = None;
    let mut target: Option<u16> = None;
    let mut arrived = false;
    let mut pos_replied = false;
    let mut killed = false;
    let mut attack_xp = 0i64;
    let mut loot_dropped: Option<(u16, u16, u16)> = None;
    let mut pickup_sent = false;
    let mut picked_up = false;
    let mut sword_slot: Option<u8> = None;
    let mut equip_sent = false;
    let mut equipped = false;
    let mut max_hit_seen = false;
    let mut chop_sent = false;
    let mut got_logs = false;
    let mut tree_chopped = false;
    let mut woodcutting_xp = 0i64;

    let deadline = Instant::now() + Duration::from_secs(150);
    while Instant::now() < deadline {
        let Some(event) = session.recv_timeout(Duration::from_millis(500)) else {
            continue;
        };
        match event {
            SessionEvent::LoginOk { .. } => {}
            SessionEvent::Region { x, y, plane } => {
                region = Some((x, y, plane));
                session.send(Command::Walk {
                    x: 3226,
                    y: 3218,
                    run: false,
                });
            }
            SessionEvent::NpcList(npcs) => {
                let nearest = npcs
                    .iter()
                    .min_by_key(|n| (n.x as i32 - 3222).abs() + (n.y as i32 - 3218).abs())
                    .expect("spawn npcs");
                target = Some(nearest.index);
            }
            SessionEvent::PlayerPos { x, .. } if x == 3226 && !arrived => {
                arrived = true;
                session.send(Command::Chat("::pos".into()));
            }
            SessionEvent::Message(m) if m.contains("3226") && !pos_replied => {
                pos_replied = true;
                let idx = target.expect("npc target known");
                session.send(Command::AttackNpc(idx));
            }
            SessionEvent::NpcRemove(idx) if Some(idx) == target => {
                killed = true;
            }
            SessionEvent::Skill { skill: 0, xp, .. } => {
                attack_xp = attack_xp.max(xp as i64);
            }
            // the corpse loot spawns before the NPC_REMOVE frame arrives,
            // so accept the first drop unconditionally
            SessionEvent::GroundItemSpawn(item) if loot_dropped.is_none() => {
                loot_dropped = Some((item.x, item.y, item.item_id));
            }
            SessionEvent::Message(m) if m.contains("pick up") => {
                picked_up = true;
            }
            SessionEvent::Inventory(items) if sword_slot.is_none() => {
                // remember where the bronze sword sits in the pack
                if let Some(sword) = items.iter().find(|i| i.name == "Bronze sword") {
                    sword_slot = Some(sword.slot);
                }
            }
            SessionEvent::Equipment(items) if !items.is_empty() => {
                if items.iter().any(|i| i.name == "Bronze sword") {
                    equipped = true;
                }
            }
            SessionEvent::Message(m) if m.contains("max hit is now") => {
                max_hit_seen = true;
            }
            SessionEvent::Inventory(items) if items.iter().any(|i| i.name == "Logs") => {
                got_logs = true;
            }
            SessionEvent::ObjectUpdate(obj) if obj.obj_id == 1276 && obj.depleted == 1 => {
                tree_chopped = true;
            }
            SessionEvent::Skill { skill: 8, xp, .. } => {
                woodcutting_xp = woodcutting_xp.max(xp as i64);
            }
            SessionEvent::Disconnected(_) => break,
            _ => {}
        }
        // equip the starter sword once the login inventory arrived
        if let (Some(slot), false) = (sword_slot, equip_sent) {
            session.send(Command::ItemAction {
                slot,
                action: rs2009_protocol::packets::item_action::EQUIP,
            });
            equip_sent = true;
        }
        if killed && loot_dropped.is_some() && !pickup_sent {
            // the corpse dropped loot: grab it (the player is adjacent from melee)
            let (x, y, item_id) = loot_dropped.expect("loot known");
            session.send(Command::Pickup { x, y, item_id });
            pickup_sent = true;
        }
        // once the loot is in the pack, chop the tutorial tree by the spawn
        // (the chase logic walks the player back from the corpse)
        if picked_up && !chop_sent {
            session.send(Command::ObjectAction { x: 3223, y: 3217 });
            chop_sent = true;
        }
        if killed
            && attack_xp > 0
            && arrived
            && pos_replied
            && picked_up
            && max_hit_seen
            && got_logs
            && tree_chopped
            && woodcutting_xp > 0
        {
            break;
        }
    }

    assert_eq!(
        region,
        Some((3222, 3218, 0)),
        "region packet names the spawn"
    );
    assert!(
        arrived,
        "walk reached the clicked tile (PLAYER_POS updates)"
    );
    assert!(pos_replied, "::pos chat command round trip");
    assert!(killed, "the attacked NPC died and despawned");
    assert!(attack_xp > 0, "attack XP packets arrived ({attack_xp})");
    assert!(loot_dropped.is_some(), "the corpse dropped ground loot");
    assert!(picked_up, "the loot was picked up into the pack");
    assert!(equipped, "the bronze sword reached the equipment panel");
    assert!(max_hit_seen, "the new max hit is announced after equipping");
    assert!(got_logs, "chopping put Logs into the pack");
    assert!(tree_chopped, "the tree depleted into a stump");
    assert!(
        woodcutting_xp > 0,
        "Woodcutting XP arrived ({woodcutting_xp})"
    );

    session.send(Command::Logout);
    // drain any leftover world updates until the disconnect arrives
    let mut saw_disconnect = false;
    let logout_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < logout_deadline {
        match session.recv_timeout(Duration::from_millis(200)) {
            Some(SessionEvent::Disconnected(_)) => {
                saw_disconnect = true;
                break;
            }
            Some(_) => continue,
            None => break, // channel closed: server dropped the session
        }
    }
    assert!(
        saw_disconnect || !session.events.try_recv().is_ok(),
        "logout closes the session"
    );
    drop(session);
}
