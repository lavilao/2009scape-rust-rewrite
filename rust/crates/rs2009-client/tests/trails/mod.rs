use super::*;
use rs2009_db::{
    accounts::{create_account, IronManMode, Rights},
    saves::{store_save, Encounter, ItemStack, Trails},
    PlayerSave,
};
use rs2009_protocol::trails::*;

#[test]
fn trails_emote_visitor_dig_and_casket_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "tracker",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    let start = rs2009_db::saves::Position {
        x: 2600,
        y: 3280,
        plane: 0,
    };
    let mut save = PlayerSave {
        position: start,
        trails: Trails {
            encounter: Some(Encounter {
                npc: LADY,
                position: start,
                hp: 0,
                ticks: 200,
                choice: 1,
            }),
            ..Trails::default()
        },
        equipment: [1133, 1075, 1379]
            .map(|id| ItemStack { id, amount: 1 })
            .to_vec(),
        inventory: [EASY, SPADE].map(|id| ItemStack { id, amount: 1 }).to_vec(),
        ..PlayerSave::default()
    };
    for skill in [
        rs2009_protocol::packets::skill_id::DEFENCE,
        rs2009_protocol::packets::skill_id::RANGED,
    ] {
        save.levels[skill] = 20;
        save.xp[skill] = rs2009_server::skills::xp_for_level(20) as i32;
    }
    store_save(&db, account.uid, &save).unwrap();
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::connect(server.ports.0, "tracker");
    let Some(SessionEvent::NpcList(list)) =
        peer.wait(|e| matches!(e, SessionEvent::NpcList(_)), 30)
    else {
        panic!("missing login NPC list");
    };
    let lady = list
        .iter()
        .find(|n| n.npc_id == LADY)
        .expect("visitor restored");
    peer.send(Command::NpcTalk(lady.index));
    let Some(SessionEvent::Dialogue(menu)) = peer.wait(
        |e| matches!(e, SessionEvent::Dialogue(d) if d.npc_index==lady.index),
        10,
    ) else {
        panic!("missing sandwich menu");
    };
    assert!(menu.line.contains(&menu.options[1]));
    peer.send(Command::DialogueChoice(1));
    peer.wait(
        |e| matches!(e, SessionEvent::NpcRemove(i) if *i==lady.index),
        10,
    )
    .expect("visitor dismissed");
    peer.wait(|e| matches!(e, SessionEvent::Inventory(items) if items.iter().any(|s|s.item_id==SANDWICHES[1])),10).expect("snack");
    peer.wait(
        |e| matches!(e, SessionEvent::Dialogue(d) if d.name.is_empty()),
        10,
    )
    .expect("closing sandwich menu");
    let click = |peer: &Peer, id: u16| {
        peer.send(Command::ItemAction {
            slot: peer.slot_of(id),
            action: client::game::item_action_for(id),
        })
    };
    click(&peer, EASY);
    peer.wait(
        |e| matches!(e,SessionEvent::Dialogue(d) if d.line.contains("Blow a raspberry at the monkey cage")),
        10,
    )
    .expect("original easy emote hint");
    peer.send(Command::DialogueChoice(0));
    peer.send(Command::Emote(2110));
    let Some(SessionEvent::NpcUpdate(uri)) = peer.wait(
        |e| matches!(e,SessionEvent::NpcUpdate(n) if n.npc_id==URI),
        10,
    ) else {
        panic!("missing Uri")
    };
    assert_eq!(uri.talkable, 1);
    peer.send(Command::NpcTalk(uri.index));
    peer.wait(
        |e| matches!(e,SessionEvent::Dialogue(d) if d.name=="Uri"),
        10,
    )
    .expect("Uri's response");
    peer.send(Command::DialogueChoice(0));
    peer.wait(
        |e| matches!(e,SessionEvent::Inventory(items) if items.iter().any(|s|s.item_id==2745)),
        10,
    )
    .expect("original Wizards' Tower map scroll");
    peer.wait(
        |e| matches!(e, SessionEvent::Dialogue(d) if d.name.is_empty()),
        10,
    )
    .expect("closing Uri's dialogue");
    assert_eq!(peer.count(EASY), 0);
    click(&peer, 2745);
    peer.wait(
        |e| matches!(e,SessionEvent::Dialogue(d) if d.line.contains("Wizards' Tower island")),
        10,
    )
    .expect("original map destination");
    peer.send(Command::DialogueChoice(0));
    // Use the existing public home command, then ordinary walking packets.
    // The cache-free integration world does not validate original terrain.
    peer.send(Command::Chat("::home".into()));
    peer.wait(
        |e| {
            matches!(
                e,
                SessionEvent::PlayerPos {
                    x: 3222,
                    y: 3218,
                    ..
                }
            )
        },
        10,
    )
    .expect("return home");
    for (x, y) in [(3180, 3180), (3140, 3152), (3110, 3152)] {
        peer.send(Command::Walk { x, y, run: true });
        peer.wait(
            |e| matches!(e, SessionEvent::PlayerPos{x:px,y:py,..} if (*px,*py)==(x,y)),
            45,
        )
        .expect("walk to the original map cross");
    }
    click(&peer, SPADE);
    peer.wait(|e|matches!(e,SessionEvent::Inventory(items) if items.iter().any(|s|s.item_id==EASY_CASKET)),10).expect("casket");
    click(&peer, EASY_CASKET);
    peer.wait(
        |e| matches!(e,SessionEvent::Inventory(items) if items.iter().any(|s|s.item_id==995)),
        10,
    )
    .expect("loot");
    assert_eq!(peer.count(EASY_CASKET), 0);
    assert_eq!(peer.count(SPADE), 1);
    peer.send(Command::Logout);
}
