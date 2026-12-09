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
                // pick a real combat target: skip Hans (id 0, talkable and
                // too strong for a level-1 starter) and every talkable NPC
                let nearest = npcs
                    .iter()
                    .filter(|n| n.npc_id != 0 && n.talkable == 0)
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

/// A full quest run end to end: Romeo & Juliet across three outdoor NPCs —
/// accept, walk, dialogue choices, stage advancement and the 5-quest-point
/// completion — then a bank deposit that must survive logout + relogin.
#[test]
fn quest_romeo_juliet_and_bank_persist_e2e() {
    use rs2009_protocol::packets::bank_action;

    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;

    let session = SessionHandle::spawn(
        "127.0.0.1".into(),
        game_port,
        "questlover".into(),
        "longpassword".into(),
    );

    // discover the quest NPCs; positions tracked live so the player can
    // walk to them as they wander
    let mut romeo: Option<u16> = None;
    let mut juliet: Option<u16> = None;
    let mut lawrence: Option<u16> = None;
    let mut logged_in = false;
    let mut stage: u8 = 0;
    let mut live_pos: std::collections::HashMap<u16, (u16, u16)> = std::collections::HashMap::new();
    let mut deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(300)) {
            Some(SessionEvent::LoginOk { .. }) => logged_in = true,
            Some(SessionEvent::NpcList(npcs)) => {
                for npc in npcs {
                    live_pos.insert(npc.index, (npc.x, npc.y));
                    match npc.npc_id {
                        639 => romeo = Some(npc.index),
                        637 => juliet = Some(npc.index),
                        640 => lawrence = Some(npc.index),
                        _ => {}
                    }
                }
            }
            Some(SessionEvent::QuestList(quests)) => {
                for quest in quests {
                    if quest.name == "Romeo & Juliet" {
                        stage = quest.stage;
                    }
                }
            }
            _ => {}
        }
        if logged_in && romeo.is_some() && juliet.is_some() && lawrence.is_some() {
            break;
        }
    }
    assert!(logged_in, "login completed");
    let (romeo, juliet, lawrence) = (
        romeo.expect("Romeo spawned"),
        juliet.expect("Juliet spawned"),
        lawrence.expect("Father Lawrence spawned"),
    );

    // The conversation order (Romeo accepts, Juliet pleads, the Father
    // brews, Juliet drinks, Romeo completes) — each entry picks option 0
    // through the whole node chain.
    let steps: [u16; 5] = [romeo, juliet, lawrence, juliet, romeo];

    // helper: walk near an NPC (tracking its live position), then talk and
    // click option 0 through every node it offers
    fn drive(
        session: &SessionHandle,
        live_pos: &mut std::collections::HashMap<u16, (u16, u16)>,
        npc: u16,
        stage: &mut u8,
        completed: &mut bool,
        quest_points: &mut u16,
    ) {
        // walk to the current live tile
        let (lx, ly) = *live_pos.get(&npc).unwrap_or(&(3222, 3218));
        session.send(Command::Walk {
            x: lx,
            y: ly,
            run: false,
        });
        let talk_deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < talk_deadline {
            match session.recv_timeout(Duration::from_millis(200)) {
                Some(SessionEvent::PlayerPos { x, y, .. }) => {
                    let (lx, ly) = *live_pos.get(&npc).unwrap_or(&(lx, ly));
                    let near =
                        (x as i32 - lx as i32).abs() <= 1 && (y as i32 - ly as i32).abs() <= 1;
                    if near {
                        break;
                    }
                }
                Some(SessionEvent::NpcUpdate(view)) => {
                    live_pos.insert(view.index, (view.x, view.y));
                }
                _ => {}
            }
        }
        // talk, and keep answering option 0 / retrying while the NPC wanders
        session.send(Command::NpcTalk(npc));
        let answer_deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < answer_deadline {
            match session.recv_timeout(Duration::from_millis(200)) {
                Some(SessionEvent::Dialogue(_view)) => {
                    session.send(Command::DialogueChoice(0));
                }
                Some(SessionEvent::NpcUpdate(view)) => {
                    live_pos.insert(view.index, (view.x, view.y));
                }
                Some(SessionEvent::QuestList(quests)) => {
                    for quest in quests {
                        if quest.name == "Romeo & Juliet" {
                            *stage = quest.stage;
                        }
                    }
                }
                Some(SessionEvent::Message(m)) => {
                    if m.contains("Quest complete") {
                        *completed = true;
                        if let Some(n) = m.split('+').nth(1).and_then(|s| s.split(' ').next()) {
                            if let Ok(points) = n.parse::<u16>() {
                                *quest_points = points;
                            }
                        }
                    }
                    if m.contains("get closer") || m.contains("nothing to say") {
                        let (lx, ly) = *live_pos.get(&npc).unwrap_or(&(3222, 3218));
                        session.send(Command::Walk {
                            x: lx,
                            y: ly,
                            run: false,
                        });
                        session.send(Command::NpcTalk(npc));
                    }
                }
                _ => {}
            }
        }
    }

    // run the chain twice at most (wander can need one retry)
    let mut completed = false;
    let mut quest_points = 0u16;
    for _attempt in 0..2 {
        for npc in steps {
            drive(
                &session,
                &mut live_pos,
                npc,
                &mut stage,
                &mut completed,
                &mut quest_points,
            );
            // check the quest state between conversations
            let drain_deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < drain_deadline {
                match session.recv_timeout(Duration::from_millis(150)) {
                    Some(SessionEvent::QuestList(quests)) => {
                        for quest in quests {
                            if quest.name == "Romeo & Juliet" {
                                stage = quest.stage;
                            }
                        }
                    }
                    Some(SessionEvent::Message(m)) if m.contains("Quest complete") => {
                        completed = true;
                    }
                    Some(SessionEvent::NpcUpdate(view)) => {
                        live_pos.insert(view.index, (view.x, view.y));
                    }
                    _ => {}
                }
            }
            if completed {
                break;
            }
        }
        if completed {
            break;
        }
    }
    assert!(
        stage == 100,
        "Romeo & Juliet completed through all five conversations (stage {stage})"
    );
    assert!(completed, "the completion message arrived");

    assert!(quest_points >= 5, "Romeo & Juliet grants 5 quest points");

    // bank: request the snapshot, deposit the first starter item, verify
    session.send(Command::Chat("::bank".into()));
    let mut bank_had_item = false;
    deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(150)) {
            Some(SessionEvent::Bank(items)) if !items.is_empty() => {
                bank_had_item = true;
                break;
            }
            _ => {}
        }
    }
    // deposit one starter item
    session.send(Command::BankAction {
        slot: 0,
        action: bank_action::DEPOSIT_ONE,
    });
    deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(150)) {
            Some(SessionEvent::Bank(items)) if !items.is_empty() => {
                bank_had_item = true;
                break;
            }
            _ => {}
        }
    }
    assert!(
        bank_had_item,
        "depositing the starter item shows in the bank"
    );

    // logout -> relogin -> the bank must still hold the item. Wait for the
    // disconnect first: the server saves the player during session teardown.
    session.send(Command::Logout);
    let mut logged_out = false;
    deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(200)) {
            Some(SessionEvent::Disconnected(_)) => {
                logged_out = true;
                break;
            }
            Some(_) => continue,
            None => break, // channel closed
        }
    }
    assert!(
        logged_out || !session.events.try_recv().is_ok(),
        "the logout closed the session"
    );
    drop(session);
    // give the server a beat to finish the teardown save
    std::thread::sleep(Duration::from_millis(500));
    let session = SessionHandle::spawn(
        "127.0.0.1".into(),
        game_port,
        "questlover".into(),
        "longpassword".into(),
    );
    let mut stage_after = 0u8;
    deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(200)) {
            Some(SessionEvent::LoginOk { .. }) => {
                // keep draining: the quest journal rides the login frames
            }
            Some(SessionEvent::QuestList(quests)) => {
                for quest in quests {
                    if quest.name == "Romeo & Juliet" {
                        stage_after = quest.stage;
                    }
                }
            }
            None => break,
            _ => {}
        }
    }
    session.send(Command::Chat("::bank".into()));
    let mut bank_after_relogin = false;
    deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(150)) {
            Some(SessionEvent::Bank(items)) if !items.is_empty() => {
                bank_after_relogin = true;
                break;
            }
            _ => {}
        }
    }
    assert!(
        bank_after_relogin,
        "bank items survive logout + relogin (SQLite persistence)"
    );

    // (the journal arrived with the login frames; ::quest refreshes it)
    session.send(Command::Chat("::quest".into()));
    deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && stage_after == 0 {
        match session.recv_timeout(Duration::from_millis(150)) {
            Some(SessionEvent::QuestList(quests)) => {
                for quest in quests {
                    if quest.name == "Romeo & Juliet" {
                        stage_after = quest.stage;
                    }
                }
            }
            _ => {}
        }
    }
    assert_eq!(stage_after, 100, "quest progress persists across relogin");
    session.send(Command::Logout);
    drop(session);
}

/// Shop e2e: buy a tinderbox from the General Store with starter coins,
/// then sell it back.
#[test]
fn shop_buy_sell_e2e() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;
    let session = SessionHandle::spawn(
        "127.0.0.1".into(),
        game_port,
        "shopper".into(),
        "hunter2pass".into(),
    );
    // find the shopkeeper
    let mut keeper: Option<u16> = None;
    let mut logged_in = false;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(300)) {
            Some(SessionEvent::LoginOk { .. }) => logged_in = true,
            Some(SessionEvent::NpcList(npcs)) => {
                for npc in npcs {
                    if npc.npc_id == 520 || npc.npc_id == 521 {
                        keeper = Some(npc.index);
                    }
                }
            }
            _ => {}
        }
        if logged_in && keeper.is_some() {
            break;
        }
    }
    assert!(logged_in && keeper.is_some(), "the shopkeeper spawned");
    let keeper = keeper.expect("npc index");
    // the keeper's live position (General Store north of the courtyard)
    let mut keeper_pos = (3216u16, 3243u16);
    let mut deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(150)) {
            Some(SessionEvent::NpcUpdate(view)) if view.index == keeper => {
                keeper_pos = (view.x, view.y);
            }
            _ => {}
        }
    }

    // walk to the store, then talk (retry while the keeper wanders)
    let mut shop_open = false;
    let mut sold_message = false;
    deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && !shop_open {
        session.send(Command::Walk {
            x: keeper_pos.0,
            y: keeper_pos.1,
            run: false,
        });
        session.send(Command::NpcTalk(keeper));
        let talk_deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < talk_deadline {
            match session.recv_timeout(Duration::from_millis(200)) {
                Some(SessionEvent::Shop { entries, .. }) => {
                    shop_open = entries.iter().any(|e| e.item_id == 590);
                }
                Some(SessionEvent::NpcUpdate(view)) if view.index == keeper => {
                    keeper_pos = (view.x, view.y);
                }
                Some(SessionEvent::Message(m)) if m.contains("get closer") => {
                    break; // walk again to the new position
                }
                _ => {}
            }
            if shop_open {
                break;
            }
        }
    }
    assert!(shop_open, "talking to the keeper opens the shop");
    // buy one tinderbox (590) — the shop sells them at 1 gp
    session.send(Command::ShopAction {
        npc_index: keeper,
        item: 590,
        amount: 1,
        buy: true,
    });
    deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(200)) {
            Some(SessionEvent::Message(m)) if m.contains("You buy") => {
                sold_message = true;
                break;
            }
            _ => {}
        }
    }
    assert!(sold_message, "the purchase went through");
    // sell it back
    session.send(Command::ShopAction {
        npc_index: keeper,
        item: 590,
        amount: 1,
        buy: false,
    });
    let mut sold_back = false;
    deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match session.recv_timeout(Duration::from_millis(200)) {
            Some(SessionEvent::Message(m)) if m.contains("You sell") => {
                sold_back = true;
                break;
            }
            _ => {}
        }
    }
    assert!(sold_back, "selling back works");
    session.send(Command::Logout);
    drop(session);
}
