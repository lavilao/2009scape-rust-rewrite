use super::*;
use rs2009_db::{
    accounts::{create_account, IronManMode, Rights},
    saves::{store_save, ItemStack, Position},
    PlayerSave,
};
use rs2009_protocol::{capes, packets::skill_id};

#[test]
fn cape_shop_bundle_equipment_and_mastery_boost_over_tcp() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let account = create_account(
        &db,
        "master",
        "hunter2pass",
        Rights::Player,
        IronManMode::None,
    )
    .unwrap();
    let mut save = PlayerSave {
        position: Position {
            x: 2868,
            y: 3542,
            plane: 0,
        },
        inventory: vec![ItemStack {
            id: 995,
            amount: 99_000,
        }],
        ..PlayerSave::default()
    };
    save.xp[skill_id::STRENGTH] = 13_034_431;
    store_save(&db, account.uid, &save).unwrap();
    let server = runtime.block_on(boot_with_db(db));
    let mut peer = Peer::connect(server.ports.0, "master");
    let Some(SessionEvent::NpcList(npcs)) =
        peer.wait(|e| matches!(e, SessionEvent::NpcList(_)), 30)
    else {
        panic!("missing NPC list");
    };
    let cape = capes::item(9750).unwrap();
    let master = npcs
        .iter()
        .find(|n| n.npc_id == cape.master && n.plane == 0)
        .expect("ground floor Sloane");
    peer.send(Command::CapeShop(master.index));
    let Some(SessionEvent::Shop { npc_index, entries }) =
        peer.wait(|e| matches!(e, SessionEvent::Shop { .. }), 10)
    else {
        panic!("missing cape shop, messages {:?}", peer.messages);
    };
    assert_eq!(npc_index, master.index);
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!((entry.item_id, entry.price), (cape.base, 99_000));
    peer.send(Command::ShopAction {
        npc_index,
        item: entry.item_id,
        amount: 1,
        buy: true,
    });
    peer.wait(|e| matches!(e, SessionEvent::Inventory(items) if items.iter().any(|i| i.item_id == cape.base)), 10).expect("cape purchase");
    assert_eq!(peer.count(cape.hood()), 1);
    assert_eq!(peer.count(995), 0);
    peer.send(Command::ItemAction {
        slot: peer.slot_of(cape.base),
        action: client::game::item_action_for(cape.base),
    });
    peer.wait(|e| matches!(e, SessionEvent::Equipment(items) if items.iter().any(|i| i.item_id == cape.base)), 10).expect("cape equipped");
    peer.send(Command::Emote(cape.sequence));
    peer.wait(|e| matches!(e, SessionEvent::Skill {skill, level:100, xp:13_034_431} if usize::from(*skill) == skill_id::STRENGTH), 10).expect("temporary strength boost");
    peer.send(Command::Logout);
}
