//! Activity menus and rewards as seen by the headless client over TCP.
use super::*;
use rs2009_db::{
    accounts::{create_account, IronManMode, Rights},
    saves::{store_save, ItemStack, Position},
    PlayerSave,
};
use rs2009_protocol::{
    activities::JOBS,
    arenas,
    competition::Game,
    packets::{skill_id, DialogueView},
    skilling_games,
};

const COINS: u16 = 995;

fn beside(x: u16, y: u16, inventory: Vec<ItemStack>) -> PlayerSave {
    PlayerSave {
        position: Position {
            x,
            y: y + 1,
            plane: 0,
        },
        inventory,
        ..PlayerSave::default()
    }
}

fn seed(db: &Db, name: &str, save: &PlayerSave) {
    let account =
        create_account(db, name, "hunter2pass", Rights::Player, IronManMode::None).unwrap();
    store_save(db, account.uid, save).unwrap();
}

fn menu(peer: &mut Peer, index: u16) -> DialogueView {
    let Some(SessionEvent::Dialogue(view)) = peer.wait(
        |e| matches!(e, SessionEvent::Dialogue(d) if d.npc_index == index && !d.name.is_empty()),
        10,
    ) else {
        panic!("no menu for {index}, messages: {:?}", peer.messages);
    };
    view
}

fn expect_item(peer: &mut Peer, id: u16, amount: u32) {
    let update = peer.wait(
        |e| {
            matches!(e, SessionEvent::Inventory(items)
                if items.iter().any(|i| i.item_id == id && i.amount == amount))
        },
        10,
    );
    assert!(
        update.is_some(),
        "missing {amount} x {id}, messages: {:?}",
        peer.messages
    );
    assert_eq!(peer.count(id), amount);
}

fn logout(peer: &mut Peer) {
    peer.send(Command::Logout);
    peer.wait(|e| matches!(e, SessionEvent::Disconnected(_)), 10)
        .expect("saved logout");
}

#[test]
fn delivery_consumes_goods_and_clears_the_assignment_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let logs = vec![
        ItemStack {
            id: 1511,
            amount: 1
        };
        20
    ];
    seed(&db, "courier", &beside(3224, 3227, logs));
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::connect(server.ports.0, "courier");
    let Some(SessionEvent::NpcList(npcs)) =
        peer.wait(|e| matches!(e, SessionEvent::NpcList(_)), 30)
    else {
        panic!("no NPCs on login");
    };
    let steward = npcs.iter().find(|n| n.npc_id == JOBS).expect("job steward");
    assert_eq!(steward.talkable, 1);
    let talk = |peer: &mut Peer| {
        peer.send(Command::NpcTalk(steward.index));
        menu(peer, steward.index)
    };
    assert_eq!(talk(&mut peer).options[0], "Woodcutting (5000 coins)");
    assert_eq!(peer.count(1511), 20);
    peer.send(Command::DialogueChoice(0));
    assert_eq!(talk(&mut peer).options[0], "Deliver order");
    peer.send(Command::DialogueChoice(0));
    expect_item(&mut peer, COINS, 5000);
    assert_eq!(peer.count(1511), 0);
    assert_eq!(talk(&mut peer).options[0], "Woodcutting (5000 coins)");
    peer.send(Command::Logout);
}

#[test]
fn furnace_consumes_both_ores_and_grants_smithing_xp_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let id = skilling_games::FURNACE;
    let &(_, _, x, y) = skilling_games::site(id).unwrap();
    let ore = [436, 438].map(|id| ItemStack { id, amount: 1 }).to_vec();
    seed(&db, "smelter", &beside(x, y, ore));
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::login(server.ports.0, "smelter");
    peer.send(Command::ObjectAction { x, y });
    assert!(menu(&mut peer, id).options[0].starts_with("Bronze"));
    peer.send(Command::DialogueChoice(0));
    expect_item(&mut peer, 2349, 1);
    assert_eq!((peer.count(436), peer.count(438)), (0, 0));
    peer.wait(
        |e| {
            matches!(e, SessionEvent::Skill { skill, xp, .. }
                if *skill as usize == skill_id::SMITHING && *xp > 0)
        },
        10,
    )
    .expect("Smithing XP update");
    peer.send(Command::Logout);
}

#[test]
fn wand_exchange_debits_all_four_balances_across_relogin_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let &(_, _, x, y) = arenas::site(arenas::SHOP).unwrap();
    let mut save = beside(x, y, vec![]);
    save.arenas.pizazz = [1, 2, 3, 4];
    seed(&db, "trainee", &save);
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::login(server.ports.0, "trainee");
    peer.send(Command::ObjectAction { x, y });
    assert_eq!(menu(&mut peer, arenas::SHOP).line, "Pizazz T 1 A 2 G 3 E 4");
    peer.send(Command::DialogueChoice(0));
    expect_item(&mut peer, 6908, 1);
    logout(&mut peer);
    let mut peer = Peer::login(server.ports.0, "trainee");
    peer.send(Command::ObjectAction { x, y });
    assert_eq!(menu(&mut peer, arenas::SHOP).line, "Pizazz T 0 A 1 G 2 E 3");
    assert_eq!(peer.count(6908), 1);
    peer.send(Command::Logout);
}

#[test]
fn duel_requires_confirmation_and_pays_a_disconnect_once_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let (_, x, y) = Game::Duel.board();
    let id = Game::Duel as u16;
    let save = beside(
        x,
        y,
        vec![ItemStack {
            id: COINS,
            amount: 150,
        }],
    );
    for name in ["red", "blue"] {
        seed(&db, name, &save);
    }
    let server = rt.block_on(boot_with_db(db));
    let port = server.ports.0;
    let mut red = Peer::login(port, "red");
    let mut blue = Peer::login(port, "blue");
    for peer in [&mut red, &mut blue] {
        peer.send(Command::ObjectAction { x, y });
        assert_eq!(menu(peer, id).options[0], "Choose stake and rules");
        peer.send(Command::DialogueChoice(0));
        assert!(menu(peer, id).options[1].starts_with("100 coins"));
        peer.send(Command::DialogueChoice(1));
    }
    for (peer, opponent) in [(&mut red, "blue"), (&mut blue, "red")] {
        let review = peer.wait(
            |e| {
                matches!(e, SessionEvent::Dialogue(d) if d.npc_index == id
                    && d.line.contains(opponent) && d.line.contains("100 gp each"))
            },
            10,
        );
        assert!(review.is_some(), "missing stake review for {opponent}");
    }
    red.send(Command::DialogueChoice(1));
    assert_eq!(menu(&mut red, id).options, ["Cancel"]);
    assert_eq!(red.count(COINS), 150);
    blue.send(Command::DialogueChoice(1));
    expect_item(&mut red, COINS, 50);
    expect_item(&mut blue, COINS, 50);
    logout(&mut blue);
    expect_item(&mut red, COINS, 250);
    logout(&mut red);
    let mut red = Peer::login(port, "red");
    red.send(Command::ObjectAction { x, y });
    assert!(menu(&mut red, id).line.starts_with("1 wins."));
    let blue = Peer::login(port, "blue");
    assert_eq!((red.count(COINS), blue.count(COINS)), (250, 50));
    red.send(Command::Logout);
    blue.send(Command::Logout);
}
