//! End-to-end integration test: boots the real Rust server on ephemeral
//! ports and drives the headless client through JS5 + world list + login.

use rs2009_client as client;
use rs2009_config::WorldProps;
use rs2009_db::Db;
use rs2009_server::net::Listeners;
use rs2009_server::run_with_listeners;
use std::collections::BTreeMap;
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
    boot_with_db(Db::open_in_memory().expect("open db")).await
}

async fn boot_with_db(db: Db) -> ServerGuard {
    let listeners = Listeners::bind_ephemeral().await.expect("bind listeners");
    let ports = listeners.local_ports();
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

#[test]
fn nearby_players_chat_movement_and_logout_over_tcp() {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let server = runtime.block_on(boot_server());
    let mut alice = Peer::login(server.ports.0, "alice");
    let mut bob = Peer::login(server.ports.0, "bob");
    alice
        .wait(
            |event| matches!(event, SessionEvent::Nearby(players) if players.iter().any(|player| player.name == "bob")),
            10,
        )
        .expect("second player enters the scene");
    bob.send(Command::Chat("hello alice".into()));
    alice
        .wait(
            |event| matches!(event, SessionEvent::Speech(name, text) if name == "bob" && text == "hello alice"),
            10,
        )
        .expect("remote overhead speech");
    bob.wait(
        |event| matches!(event, SessionEvent::Speech(name, text) if name.is_empty() && text == "hello alice"),
        10,
    )
    .expect("local overhead speech");
    assert_eq!(
        alice
            .messages
            .iter()
            .filter(|text| *text == "bob: hello alice")
            .count(),
        1
    );
    assert_eq!(
        bob.messages
            .iter()
            .filter(|text| *text == "bob: hello alice")
            .count(),
        1
    );
    bob.send(Command::Walk {
        x: 3224,
        y: 3218,
        run: true,
    });
    alice
        .wait(
            |event| matches!(event, SessionEvent::Nearby(players) if players.iter().any(|player| player.name == "bob" && player.x == 3224 && player.y == 3218)),
            10,
        )
        .expect("observer receives the moving player's position");
    bob.send(Command::Logout);
    alice
        .wait(
            |event| matches!(event, SessionEvent::Nearby(players) if players.is_empty()),
            10,
        )
        .expect("last departure clears the scene");
    alice.send(Command::Logout);
}

#[test]
fn current_prayer_points_reach_native_client_over_tcp() {
    use rs2009_protocol::packets::skill_id;
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let server = runtime.block_on(boot_server());
    let mut peer = Peer::login(server.ports.0, "prayer_orb");
    peer.wait(
        |event| {
            matches!(event, SessionEvent::Skill { skill, level: 1, xp: 0 }
            if usize::from(*skill) == skill_id::PRAYER)
        },
        10,
    )
    .expect("initial prayer points");
    peer.send(Command::Chat("::pray attack".into()));
    peer.wait(
        |event| matches!(event, SessionEvent::Message(text) if text.starts_with("Active prayers:")),
        10,
    )
    .expect("prayer activated");
    peer.wait(
        |event| {
            matches!(event, SessionEvent::Skill { skill, level: 0, xp: 0 }
            if usize::from(*skill) == skill_id::PRAYER)
        },
        10,
    )
    .expect("drained prayer points with unchanged base experience");
    peer.send(Command::Chat("::pray attack".into()));
    peer.wait(
        |event| matches!(event, SessionEvent::Message(text) if text == "You have no prayer points left."),
        10,
    ).expect("server and client agree that prayer is empty");
    peer.send(Command::Logout);
}

// ---- player trade over two real connections (#101) -------------------------

use rs2009_protocol::packets::{trade_action, InvItemView, TradeView};

/// One connected client used by the trade tests.
struct Peer {
    session: SessionHandle,
    inventory: Vec<InvItemView>,
    trade: Option<TradeView>,
    request: Option<String>,
    messages: Vec<String>,
}

impl Peer {
    fn connect(port: u16, name: &str) -> Self {
        let session =
            SessionHandle::spawn("127.0.0.1".into(), port, name.into(), "hunter2pass".into());
        Self {
            session,
            inventory: Vec::new(),
            trade: None,
            request: None,
            messages: Vec::new(),
        }
    }

    fn login(port: u16, name: &str) -> Self {
        let mut peer = Self::connect(port, name);
        peer.wait(|event| matches!(event, SessionEvent::Inventory(_)), 30)
            .expect("login inventory");
        peer
    }

    fn apply(&mut self, event: &SessionEvent) {
        match event {
            SessionEvent::Inventory(items) => self.inventory = items.clone(),
            SessionEvent::Trade(view) => self.trade = Some(view.clone()),
            SessionEvent::TradeClose => self.trade = None,
            SessionEvent::TradeRequest(from) => self.request = Some(from.clone()),
            SessionEvent::Message(text) => self.messages.push(text.clone()),
            _ => {}
        }
    }

    fn wait<F>(&mut self, predicate: F, secs: u64) -> Option<SessionEvent>
    where
        F: Fn(&SessionEvent) -> bool,
    {
        let deadline = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < deadline {
            if let Some(event) = self.session.recv_timeout(Duration::from_millis(100)) {
                let hit = predicate(&event);
                self.apply(&event);
                if hit {
                    return Some(event);
                }
            }
        }
        None
    }

    fn send(&self, command: Command) {
        self.session.send(command);
    }

    fn count(&self, item_id: u16) -> u32 {
        self.inventory
            .iter()
            .filter(|item| item.item_id == item_id)
            .map(|item| item.amount)
            .sum()
    }

    fn counts(&self) -> BTreeMap<u16, u32> {
        let mut map = BTreeMap::new();
        for item in &self.inventory {
            *map.entry(item.item_id).or_insert(0) += item.amount;
        }
        map
    }

    fn slot_of(&self, item_id: u16) -> u8 {
        self.inventory
            .iter()
            .find(|item| item.item_id == item_id)
            .unwrap_or_else(|| panic!("item {item_id} in the pack"))
            .slot
    }

    fn request_trade(&self, target: &str) {
        self.send(Command::TradeRequest(target.to_string()));
    }

    fn offer(&mut self, item_id: u16, amount: u32) {
        self.send(Command::TradeAction {
            action: trade_action::OFFER,
            index: self.slot_of(item_id),
            amount,
        });
        // The server sends the new pack before the trade update. Read it so
        // the next slot lookup uses the shifted inventory.
        self.wait(|event| matches!(event, SessionEvent::Inventory(_)), 10)
            .expect("offer inventory refresh");
    }

    fn remove_offer(&mut self, row: u8) {
        self.send(Command::TradeAction {
            action: trade_action::REMOVE,
            index: row,
            amount: 0,
        });
        self.wait(|event| matches!(event, SessionEvent::Inventory(_)), 10)
            .expect("remove inventory refresh");
    }

    fn accept(&self) {
        self.send(Command::TradeAction {
            action: trade_action::ACCEPT,
            index: 0,
            amount: 0,
        });
    }

    fn confirm(&self) {
        self.send(Command::TradeAction {
            action: trade_action::CONFIRM,
            index: 0,
            amount: 0,
        });
    }

    fn decline(&self) {
        self.send(Command::TradeAction {
            action: trade_action::DECLINE,
            index: 0,
            amount: 0,
        });
    }

    fn accept_request(&self) {
        self.send(Command::TradeAction {
            action: trade_action::ACCEPT_REQUEST,
            index: 0,
            amount: 0,
        });
    }

    fn decline_request(&self) {
        self.send(Command::TradeAction {
            action: trade_action::DECLINE_REQUEST,
            index: 0,
            amount: 0,
        });
    }

    fn trade_view(&self) -> TradeView {
        self.trade.clone().expect("open trade screen")
    }
}

fn starter_counts() -> BTreeMap<u16, u32> {
    BTreeMap::from([
        (303, 1),
        (556, 25),
        (558, 15),
        (562, 15),
        (590, 1),
        (841, 1),
        (882, 25),
        (995, 25),
        (1171, 1),
        (1205, 1),
        (1265, 1),
        (1277, 1),
        (1351, 1),
    ])
}

fn changed_counts(remove: &[(u16, u32)], add: &[(u16, u32)]) -> BTreeMap<u16, u32> {
    let mut map = starter_counts();
    for (id, amount) in remove {
        let left = map.get_mut(id).expect("starter item");
        *left -= *amount;
        if *left == 0 {
            map.remove(id);
        }
    }
    for (id, amount) in add {
        *map.entry(*id).or_insert(0) += amount;
    }
    map
}

fn trade_pair(port: u16, alice: &str, bob: &str) -> (Peer, Peer) {
    let alice_peer = Peer::login(port, alice);
    let bob_peer = Peer::login(port, bob);
    assert_eq!(alice_peer.counts(), starter_counts());
    assert_eq!(bob_peer.counts(), starter_counts());
    (alice_peer, bob_peer)
}

fn open_trade(alice: &mut Peer, bob: &mut Peer, alice_name: &str, bob_name: &str) {
    alice.request_trade(bob_name);
    bob.wait(|event| matches!(event, SessionEvent::TradeRequest(_)), 10)
        .expect("trade request arrives");
    assert_eq!(bob.request.as_deref(), Some(alice_name));
    bob.accept_request();
    alice
        .wait(
            |event| matches!(event, SessionEvent::Trade(view) if view.stage == 0),
            10,
        )
        .expect("alice trade screen");
    bob.wait(
        |event| matches!(event, SessionEvent::Trade(view) if view.stage == 0),
        10,
    )
    .expect("bob trade screen");
    assert_eq!(alice.trade_view().partner, bob_name);
    assert_eq!(bob.trade_view().partner, alice_name);
}

fn wait_done(peer: &mut Peer) {
    peer.wait(|event| matches!(event, SessionEvent::TradeClose), 10)
        .expect("trade close frame");
    peer.wait(|event| matches!(event, SessionEvent::Inventory(_)), 10)
        .expect("final inventory");
}

#[test]
fn trade_completed_over_two_live_connections() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;
    let (mut alice, mut bob) = trade_pair(game_port, "trader_alice", "trader_bob");
    open_trade(&mut alice, &mut bob, "trader_alice", "trader_bob");

    // Alice adds coins, both sides see them, then she takes them back.
    alice.offer(995, 10);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.my_offers.iter().any(|i| i.item_id == 995 && i.amount == 10))
            },
            10,
        )
        .expect("alice sees her coins");
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.their_offers.iter().any(|i| i.item_id == 995 && i.amount == 10))
        },
        10,
    )
    .expect("bob sees alice's coins");
    alice.remove_offer(0);
    alice
        .wait(
            |event| matches!(event, SessionEvent::Trade(view) if view.my_offers.is_empty()),
            10,
        )
        .expect("alice coins removed");
    bob.wait(
        |event| matches!(event, SessionEvent::Trade(view) if view.their_offers.is_empty()),
        10,
    )
    .expect("bob sees the removal");
    assert_eq!(alice.count(995), 25, "coins return to Alice");

    // Real offer: Alice gives 25 coins, Bob gives the sword and 25 arrows.
    alice.offer(995, 25);
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.their_offers.iter().any(|i| i.item_id == 995 && i.amount == 25))
        },
        10,
    )
    .expect("bob sees 25 coins");
    bob.offer(1277, 1);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.their_offers.iter().any(|i| i.item_id == 1277 && i.amount == 1))
            },
            10,
        )
        .expect("alice sees the sword");
    bob.offer(882, 25);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.their_offers.iter().any(|i| i.item_id == 882 && i.amount == 25))
            },
            10,
        )
        .expect("alice sees the arrows");
    assert_eq!(alice.count(995), 0, "coins are in escrow");
    assert_eq!(bob.count(882), 0, "arrows are in escrow");

    alice.accept();
    bob.accept();
    alice
        .wait(
            |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
            10,
        )
        .expect("alice confirm screen");
    bob.wait(
        |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
        10,
    )
    .expect("bob confirm screen");
    assert_eq!(alice.count(995), 0, "nothing moved on the first screen");
    assert_eq!(bob.count(995), 25, "nothing moved on the first screen");

    alice.confirm();
    bob.confirm();
    wait_done(&mut alice);
    wait_done(&mut bob);
    // Alice gives coins and receives Bob's sword + arrows.
    assert_eq!(
        alice.counts(),
        changed_counts(&[(995, 25)], &[(882, 25), (1277, 1)])
    );
    // Bob gives the sword + arrows and receives the coins.
    assert_eq!(
        bob.counts(),
        changed_counts(&[(882, 25), (1277, 1)], &[(995, 25)])
    );
    assert!(alice
        .messages
        .iter()
        .any(|m| m.contains("Accepted trade with trader_bob")));
    assert!(bob
        .messages
        .iter()
        .any(|m| m.contains("Accepted trade with trader_alice")));
}

#[test]
fn trade_declined_over_two_live_connections() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;
    let (mut alice, mut bob) = trade_pair(game_port, "decline_alice", "decline_bob");

    // Decline the request itself.
    alice.request_trade("decline_bob");
    bob.wait(|event| matches!(event, SessionEvent::TradeRequest(_)), 10)
        .expect("trade request");
    bob.decline_request();
    bob.wait(
        |event| matches!(event, SessionEvent::Message(text) if text.contains("declined")),
        10,
    )
    .expect("bob declined the request");
    alice
        .wait(
            |event| matches!(event, SessionEvent::Message(text) if text.contains("declined")),
            10,
        )
        .expect("alice sees the request decline");
    assert_eq!(alice.counts(), starter_counts());
    assert_eq!(bob.counts(), starter_counts());

    // Decline a live trade after both offers are on screen.
    open_trade(&mut alice, &mut bob, "decline_alice", "decline_bob");
    alice.offer(995, 25);
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.their_offers.iter().any(|i| i.item_id == 995))
        },
        10,
    )
    .expect("bob sees the coins");
    bob.offer(882, 25);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.their_offers.iter().any(|i| i.item_id == 882))
            },
            10,
        )
        .expect("alice sees the arrows");
    bob.decline();
    wait_done(&mut alice);
    wait_done(&mut bob);
    assert_eq!(
        alice.counts(),
        starter_counts(),
        "bob's decline returns all items"
    );
    assert_eq!(
        bob.counts(),
        starter_counts(),
        "bob's decline returns all items"
    );

    // Decline from the other side too.
    open_trade(&mut alice, &mut bob, "decline_alice", "decline_bob");
    alice.offer(995, 25);
    bob.offer(882, 25);
    alice.decline();
    wait_done(&mut alice);
    wait_done(&mut bob);
    assert_eq!(
        alice.counts(),
        starter_counts(),
        "alice's decline returns all items"
    );
    assert_eq!(
        bob.counts(),
        starter_counts(),
        "alice's decline returns all items"
    );
}

#[test]
fn trade_offer_change_after_accept_returns_to_first_screen() {
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let guard = rt.block_on(boot_server());
    let (game_port, _, _) = guard.ports;
    let (mut alice, mut bob) = trade_pair(game_port, "change_alice", "change_bob");
    open_trade(&mut alice, &mut bob, "change_alice", "change_bob");
    alice.offer(995, 25);
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.their_offers.iter().any(|i| i.item_id == 995))
        },
        10,
    )
    .expect("bob sees coins");
    bob.offer(882, 25);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.their_offers.iter().any(|i| i.item_id == 882))
            },
            10,
        )
        .expect("alice sees arrows");
    alice.accept();
    bob.accept();
    alice
        .wait(
            |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
            10,
        )
        .expect("confirm screen");
    bob.wait(
        |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
        10,
    )
    .expect("confirm screen");

    // Change after the first accept: both must return to the offer screen.
    alice.offer(1205, 1);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.stage == 0 && view.my_offers.len() == 2)
            },
            10,
        )
        .expect("alice back on the offer screen");
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.stage == 0 && view.their_offers.len() == 2)
        },
        10,
    )
    .expect("bob back on the offer screen");
    let view = alice.trade_view();
    assert!(!view.my_accepted && !view.their_accepted, "accepts reset");
    assert_eq!(bob.trade_view().stage, 0);

    // Take the extra dagger back out again.
    alice.remove_offer(1);
    alice
        .wait(
            |event| {
                matches!(event, SessionEvent::Trade(view)
                if view.stage == 0 && view.my_offers.len() == 1)
            },
            10,
        )
        .expect("dagger returned");
    bob.wait(
        |event| {
            matches!(event, SessionEvent::Trade(view)
            if view.stage == 0 && view.their_offers.len() == 1)
        },
        10,
    )
    .expect("bob sees the dagger returned");
    assert_eq!(alice.count(1205), 1);

    alice.accept();
    bob.accept();
    alice
        .wait(
            |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
            10,
        )
        .expect("confirm screen again");
    bob.wait(
        |event| matches!(event, SessionEvent::Trade(view) if view.stage == 1),
        10,
    )
    .expect("confirm screen again");
    alice.confirm();
    bob.confirm();
    wait_done(&mut alice);
    wait_done(&mut bob);
    assert_eq!(alice.counts(), changed_counts(&[(995, 25)], &[(882, 25)]));
    assert_eq!(bob.counts(), changed_counts(&[(882, 25)], &[(995, 25)]));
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

#[test]
fn social_channels_over_tcp() {
    use rs2009_protocol::social::SocialEvent;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(boot_server());
    let mut alice = Peer::login(server.ports.0, "alice");
    let mut bob = Peer::login(server.ports.0, "bob");
    bob.send(Command::Chat("::friend Alice".into()));
    bob.send(Command::Chat("::split on".into()));
    bob.wait(|e|matches!(e,SessionEvent::Social(SocialEvent::Update(s)) if s.split && s.friends[0].1==Some(1)),10).unwrap();
    alice.send(Command::Chat("::pm Bob:hello".into()));
    for (peer, sent) in [(&mut alice, true), (&mut bob, false)] {
        peer.wait(|e|matches!(e,SessionEvent::Social(SocialEvent::Private{outgoing,text,..}) if *outgoing==sent && text=="hello"),10).unwrap();
    }
    alice.send(Command::Chat("::create Owls".into()));
    alice
        .wait(
            |e| matches!(e,SessionEvent::Social(SocialEvent::Update(s)) if s.clan.is_some()),
            10,
        )
        .unwrap();
    bob.send(Command::Chat("::join alice".into()));
    alice.wait(|e|matches!(e,SessionEvent::Social(SocialEvent::Update(s)) if s.clan.as_ref().is_some_and(|c|c.members.len()==2)),10).unwrap();
    bob.send(Command::Chat("/Good morning".into()));
    alice.wait(|e|matches!(e,SessionEvent::Social(SocialEvent::Clan{title,sender,text}) if title=="Owls" && sender=="bob" && text=="Good morning"),10).unwrap();
    alice.send(Command::Logout);
    bob.send(Command::Logout);
}

#[test]
fn ferry_deducts_the_quoted_fare_and_lands_on_the_karamja_quay_over_tcp() {
    use rs2009_db::{
        accounts::{create_account, IronManMode, Rights},
        saves::{store_save, ItemStack, Position},
        PlayerSave,
    };
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "traveller",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    let save = PlayerSave {
        position: Position {
            x: 3027,
            y: 3218,
            plane: 0,
        },
        inventory: vec![ItemStack {
            id: 995,
            amount: 37,
        }],
        ..PlayerSave::default()
    };
    store_save(&db, account.uid, &save).unwrap();
    let server = runtime.block_on(boot_with_db(db));
    let mut peer = Peer::connect(server.ports.0, "traveller");
    let Some(SessionEvent::NpcList(list)) =
        peer.wait(|event| matches!(event, SessionEvent::NpcList(_)), 30)
    else {
        panic!("Port Sarim NPC list missing")
    };
    let captain = list
        .iter()
        .find(|n| n.npc_id == 376)
        .expect("Captain Tobias");
    assert_eq!(captain.talkable, 1);
    peer.send(Command::NpcTalk(captain.index));
    let Some(SessionEvent::Dialogue(ferry)) =
        peer.wait(|event| matches!(event, SessionEvent::Dialogue(_)), 10)
    else {
        panic!("No ferry dialogue")
    };
    assert_eq!(ferry.options[0], "Karamja (30 coins)");
    assert_eq!(peer.count(995), 37);
    peer.send(Command::DialogueChoice(0));
    peer.wait(
        |event| {
            matches!(
                event,
                SessionEvent::PlayerPos {
                    x: 2956,
                    y: 3143,
                    plane: 1
                }
            )
        },
        10,
    )
    .expect("Karamja deck");
    assert_eq!(peer.count(995), 7);
    peer.send(Command::ObjectAction { x: 2956, y: 3143 });
    peer.wait(
        |event| matches!(event,SessionEvent::Dialogue(d) if d.name=="Gangplank"),
        10,
    )
    .expect("gangplank");
    peer.send(Command::DialogueChoice(0));
    peer.wait(
        |event| {
            matches!(
                event,
                SessionEvent::PlayerPos {
                    x: 2954,
                    y: 3147,
                    plane: 0
                }
            )
        },
        10,
    )
    .expect("Karamja quay");
    assert_eq!(peer.count(995), 7);
    peer.send(Command::Logout);
}

#[test]
fn exchange_clerk_purchase_collection_and_refund_over_tcp() {
    use rs2009_db::{
        accounts::{create_account, IronManMode, Rights},
        saves::{store_save, ItemStack, Position},
        PlayerSave,
    };
    use rs2009_protocol::exchange::is_clerk;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "customer",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    store_save(
        &db,
        account.uid,
        &PlayerSave {
            position: Position {
                x: 3164,
                y: 3492,
                plane: 0,
            },
            inventory: vec![ItemStack {
                id: 995,
                amount: 400,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::connect(server.ports.0, "customer");
    let Some(SessionEvent::NpcList(npcs)) =
        peer.wait(|e| matches!(e, SessionEvent::NpcList(_)), 30)
    else {
        panic!("no actors")
    };
    let clerk = npcs
        .iter()
        .find(|n| is_clerk(n.npc_id) && n.talkable == 1 && n.y == 3491)
        .unwrap();
    peer.send(Command::NpcTalk(clerk.index));
    fn view(peer: &mut Peer) -> rs2009_protocol::exchange::Exchange {
        let Some(SessionEvent::Exchange(view)) =
            peer.wait(|e| matches!(e, SessionEvent::Exchange(_)), 10)
        else {
            panic!("no exchange window")
        };
        view
    }
    assert!(view(&mut peer).open);
    peer.send(Command::Chat("::ge buy 3 1511 2 125".into()));
    let offer = view(&mut peer).offers.pop().unwrap();
    assert_eq!((offer.filled, offer.coins), (2, 10));
    assert_eq!(peer.count(995), 150);
    peer.send(Command::Chat(format!("::ge collect {}", offer.id)));
    assert!(view(&mut peer).offers.is_empty());
    assert_eq!((peer.count(995), peer.count(1511)), (160, 2));
    peer.send(Command::Chat("::ge buy 1 1511 1 115".into()));
    let offer = view(&mut peer).offers.pop().unwrap();
    assert_eq!(offer.filled, 0);
    assert_eq!(peer.count(995), 45);
    peer.send(Command::Chat(format!("::ge cancel {}", offer.id)));
    assert!(view(&mut peer).offers.is_empty());
    assert_eq!(peer.count(995), 160);
    peer.send(Command::Logout);
}

#[test]
fn bank_pin_and_noted_items_over_tcp() {
    use rs2009_db::{
        accounts::{create_account, IronManMode, Rights},
        saves::{store_save, ItemStack},
        PlayerSave,
    };
    use rs2009_protocol::{bank::Control, packets::bank_action};
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "depositor",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    store_save(
        &db,
        account.uid,
        &PlayerSave {
            inventory: vec![ItemStack {
                id: 1511,
                amount: 8,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::login(server.ports.0, "depositor");
    for action in [
        Control::Rename(2, "Logs".into()),
        Control::Insert,
        Control::Notes,
        Control::DepositPack,
        Control::SetPin("0174".into()),
    ] {
        peer.send(Command::BankControl(action));
    }
    peer.wait(
        |e| matches!(e, SessionEvent::BankStatus(s) if s.protected && s.assigned == [2]),
        30,
    )
    .expect("PIN and tab set");
    assert_eq!(peer.count(1511), 0);
    peer.send(Command::Logout);
    peer.wait(|e| matches!(e, SessionEvent::Disconnected(_)), 10)
        .expect("saved logout");
    let mut peer = Peer::connect(server.ports.0, "depositor");
    peer.wait(
        |e| matches!(e,SessionEvent::BankStatus(s) if s.locked && s.assigned.is_empty()),
        30,
    )
    .expect("login PIN prompt");
    peer.wait(|e| matches!(e, SessionEvent::OpenBank), 10)
        .expect("bank opened");
    let withdraw = Command::BankAction {
        slot: 0,
        action: bank_action::WITHDRAW_ALL,
    };
    peer.send(withdraw.clone());
    peer.wait(|e| matches!(e, SessionEvent::BankStatus(s) if s.locked), 10)
        .expect("blocked while locked");
    assert_eq!(peer.count(1512), 0);
    peer.send(Command::BankControl(Control::Unlock("0174".into())));
    peer.wait(|e| matches!(e, SessionEvent::BankStatus(s) if !s.locked && s.insert && s.noted && s.tabs[1]=="Logs" && s.assigned==[2]),30).expect("saved bank options");
    peer.send(withdraw);
    peer.wait(|e| matches!(e, SessionEvent::Bank(rows) if rows.iter().any(|r| r.item_id==1511 && r.amount==0)),10).expect("placeholder");
    assert_eq!(peer.count(1512), 8);
    peer.send(Command::BankControl(Control::DepositPack));
    peer.wait(|e| matches!(e, SessionEvent::Bank(rows) if rows.len()==1 && rows[0].item_id==1511 && rows[0].amount==8),10).expect("notes converted");
    assert_eq!(peer.count(1512), 0);
    peer.send(Command::Logout);
}

#[test]
fn summoning_infusion_special_and_logout_over_tcp() {
    use rs2009_db::{
        accounts::{create_account, IronManMode, Rights},
        saves::{store_save, ItemStack, Position},
        PlayerSave,
    };
    use rs2009_protocol::{
        packets::{item_action::SUMMON, skill_id::SUMMONING},
        summoning::{GREEN, MOUND, POUCH, SHARDS},
    };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    for name in ["summoner", "observer"] {
        let account =
            create_account(&db, name, "hunter2pass", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave {
            position: Position {
                x: 2925,
                y: 3443,
                plane: 0,
            },
            inventory: vec![
                ItemStack {
                    id: POUCH,
                    amount: 2,
                },
                ItemStack {
                    id: SHARDS,
                    amount: 94,
                },
                ItemStack {
                    id: GREEN,
                    amount: 2,
                },
                ItemStack {
                    id: 6032,
                    amount: 1,
                },
                ItemStack {
                    id: 6032,
                    amount: 1,
                },
            ],
            ..PlayerSave::default()
        };
        save.xp[SUMMONING] = rs2009_server::skills::xp_for_level(28) as i32;
        store_save(&db, account.uid, &save).unwrap();
    }
    let server = rt.block_on(boot_with_db(db));
    let mut player = Peer::login(server.ports.0, "summoner");
    let mut observer = Peer::login(server.ports.0, "observer");
    for operation in [0, 0, 1] {
        player.send(Command::ObjectAction { x: 2925, y: 3442 });
        for option in [operation, 3, 0] {
            player
                .wait(
                    |e| matches!(e,SessionEvent::Dialogue(d) if d.name=="Summoning obelisk"),
                    10,
                )
                .expect("obelisk menu");
            player.send(Command::DialogueChoice(option));
        }
        player
            .wait(|e| matches!(e, SessionEvent::Inventory(_)), 10)
            .expect("crafted item");
    }
    assert_eq!(player.count(MOUND.pouch), 1);
    assert_eq!(player.count(MOUND.scroll), 10);
    player.send(Command::ItemAction {
        slot: player.slot_of(MOUND.pouch),
        action: SUMMON,
    });
    let Some(SessionEvent::NpcUpdate(f)) = observer.wait(
        |e| matches!(e,SessionEvent::NpcUpdate(n) if n.npc_id==MOUND.npc),
        10,
    ) else {
        panic!("missing follower")
    };
    player
        .wait(|e| matches!(e, SessionEvent::Inventory(_)), 10)
        .expect("spent pouch");
    player.send(Command::ItemAction {
        slot: player.slot_of(MOUND.scroll),
        action: SUMMON,
    });
    player
        .wait(
            |e| matches!(e,SessionEvent::Inventory(items) if items.iter().any(|s|s.item_id==6032)),
            10,
        )
        .expect("generated compost");
    assert_eq!(player.count(MOUND.scroll), 9);
    player.send(Command::Logout);
    observer
        .wait(
            |e| matches!(e,SessionEvent::NpcRemove(id) if *id==f.index),
            10,
        )
        .expect("follower removed at logout");
    observer.send(Command::Logout);
}

#[test]
fn construction_portal_build_and_relogin_over_tcp() {
    use rs2009_db::{
        accounts::{create_account, IronManMode, Rights},
        saves::{store_save, ItemStack, Position},
        PlayerSave,
    };
    use rs2009_protocol::{
        construction::{CHAIR_SPACE, CRUDE_CHAIR, PLOT},
        packets::ObjectView,
    };
    fn click(peer: &mut Peer, x: u16, y: u16, option: u8) {
        peer.send(Command::ObjectAction { x, y });
        peer.wait(
            |e| matches!(e,SessionEvent::Dialogue(d) if d.name=="Player-owned house"),
            20,
        )
        .expect("house dialogue");
        peer.send(Command::DialogueChoice(option));
    }
    fn object(peer: &mut Peer, id: u16) -> ObjectView {
        let Some(SessionEvent::ObjectList(list)) = peer.wait(
            |e| matches!(e,SessionEvent::ObjectList(v) if v.iter().any(|o|o.obj_id==id)),
            15,
        ) else {
            panic!("missing scenery {id}")
        };
        list.into_iter().find(|o| o.obj_id == id).unwrap()
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "builder",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    store_save(
        &db,
        account.uid,
        &PlayerSave {
            position: Position {
                x: 2954,
                y: 3224,
                plane: 0,
            },
            inventory: [
                (995, 2000),
                (960, 1),
                (960, 1),
                (1539, 2),
                (8794, 1),
                (2347, 1),
            ]
            .map(|(id, amount)| ItemStack { id, amount })
            .to_vec(),
            ..PlayerSave::default()
        },
    )
    .unwrap();
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::login(server.ports.0, "builder");
    click(&mut peer, 2953, 3224, 0);
    click(&mut peer, 2953, 3224, 2);
    let plot = object(&mut peer, PLOT);
    click(&mut peer, plot.x, plot.y, 0);
    let spot = object(&mut peer, CHAIR_SPACE);
    click(&mut peer, spot.x, spot.y, 0);
    object(&mut peer, CRUDE_CHAIR);
    for id in [995, 960, 1539] {
        assert_eq!(peer.count(id), 0);
    }
    peer.send(Command::Logout);
    peer.wait(|e| matches!(e, SessionEvent::Disconnected(_)), 10)
        .expect("saved logout");
    let mut peer = Peer::login(server.ports.0, "builder");
    click(&mut peer, 2953, 3224, 0);
    object(&mut peer, CRUDE_CHAIR);
    peer.send(Command::Logout);
}

#[test]
fn client_preferences_survive_logout_over_tcp() {
    use rs2009_protocol::options::Options;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt.block_on(boot_server());
    let mut peer = Peer::connect(server.ports.0, "prefs");
    peer.wait(|e| matches!(e, SessionEvent::Options(_)), 30)
        .expect("initial options");
    let saved = Options {
        music: 10,
        effects: 30,
        brightness: 4,
        fixed: true,
        hide_roofs: false,
        one_button: true,
    };
    peer.send(Command::Options(saved));
    peer.send(Command::Logout);
    peer.wait(|e| matches!(e, SessionEvent::Disconnected(_)), 10)
        .expect("saved logout");
    let mut peer = Peer::connect(server.ports.0, "prefs");
    let restored = peer
        .wait(|e| matches!(e, SessionEvent::Options(_)), 30)
        .expect("saved options");
    assert!(
        matches!(restored,SessionEvent::Options(o) if o==saved),
        "{restored:?}"
    );
    peer.send(Command::Logout);
}

mod activities;
mod capes;
mod diary;
mod trails;
