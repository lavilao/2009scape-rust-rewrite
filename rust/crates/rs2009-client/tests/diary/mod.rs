use super::*;
use rs2009_db::{
    accounts::{create_account, IronManMode, Rights},
    saves::{store_save, ItemStack},
    PlayerSave,
};
use rs2009_protocol::diary::Tier;

fn lumbridge_easy(peer: &mut Peer) -> Tier {
    let Some(SessionEvent::Diaries(regions)) =
        peer.wait(|e| matches!(e, SessionEvent::Diaries(_)), 10)
    else {
        panic!("missing diary update");
    };
    regions
        .into_iter()
        .find(|r| r.name == "Lumbridge")
        .unwrap()
        .tiers[0]
        .clone()
}

#[test]
fn diary_task_claim_and_relogin_over_tcp() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Db::open_in_memory().unwrap();
    let user = "diarist";
    let account =
        create_account(&db, user, "hunter2pass", Rights::Player, IronManMode::None).unwrap();
    let save = PlayerSave {
        position: rs2009_server::world::SPAWN,
        inventory: [590, 1511, 526]
            .map(|id| ItemStack { id, amount: 1 })
            .to_vec(),
        ..PlayerSave::default()
    };
    store_save(&db, account.uid, &save).unwrap();
    let server = rt.block_on(boot_with_db(db));
    let mut peer = Peer::login(server.ports.0, user);
    let tier = lumbridge_easy(&mut peer);
    assert!(tier.tasks.iter().all(|(_, done)| !done));
    for (id, expected) in [(1511, [true, false]), (526, [true, true])] {
        peer.send(Command::ItemAction {
            slot: peer.slot_of(id),
            action: client::game::item_action_for(id),
        });
        assert_eq!(
            lumbridge_easy(&mut peer).tasks.map(|(_, done)| done),
            expected
        );
    }
    peer.send(Command::ClaimDiary(tier.id));
    let claimed = lumbridge_easy(&mut peer);
    assert!(claimed.complete() && claimed.claimed);
    assert_eq!((peer.count(13560), peer.count(11185)), (1, 1));
    peer.send(Command::ClaimDiary(tier.id));
    peer.send(Command::Logout);
    peer.wait(|e| matches!(e, SessionEvent::Disconnected(_)), 10)
        .expect("saved logout");

    let mut peer = Peer::login(server.ports.0, user);
    assert_eq!(lumbridge_easy(&mut peer), claimed);
    assert_eq!((peer.count(13560), peer.count(11185)), (1, 1));
    peer.send(Command::Logout);
}
