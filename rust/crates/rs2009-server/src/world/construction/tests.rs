use super::*;
use rs2009_db::Db;
const USER: &str = "builder";
fn world(level: u8) -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    login(&mut w, USER, 0);
    w.add_player_xp(
        USER,
        skill_id::CONSTRUCTION,
        crate::skills::xp_for_level(level).into(),
    );
    w
}
fn login(w: &mut WorldState, name: &str, site: usize) {
    w.login_player(name, "pw").unwrap();
    let player = w.players.get_mut(name).unwrap();
    player.position = p(PORTALS[site].x + 1, PORTALS[site].y);
    player.inventory.clear();
    player.add_item(ITEM_COINS, 100_000);
}
fn select(w: &mut WorldState, name: &str, pos: Position, choice: u8) {
    assert!(w.object_action(name, pos.x, pos.y));
    for _ in 0..80 {
        if w.players[name].dialogue.is_some() {
            break;
        }
        w.tick_players();
    }
    assert!(
        matches!(w.players[name].dialogue, Some((_, DIALOGUE, _))),
        "no house menu at {pos:?}"
    );
    w.dialogue_choice(name, choice);
}
fn supplies(w: &mut WorldState, choice: u8) {
    select(w, USER, PORTALS[0], 1);
    w.dialogue_choice(USER, choice);
}
fn enter(w: &mut WorldState) -> Visit {
    select(w, USER, PORTALS[0], 0);
    select(w, USER, PORTALS[0], 2);
    w.players[USER].house_visit.unwrap()
}
fn cell(w: &WorldState, index: usize) -> Cell {
    w.players[USER].house.as_ref().unwrap().rooms[index].unwrap()
}
fn plot(w: &mut WorldState, i: usize, choice: u8) {
    let map = inside(&w.players[USER]).unwrap();
    let sign = map.visit.sign(map.house, i).unwrap();
    select(w, USER, sign, choice);
}
fn toggle(w: &mut WorldState) {
    w.chat(USER, "::house");
    w.dialogue_choice(USER, 0);
}

#[test]
fn portal_purchase_walk_build_use_and_reload_layout_from_sqlite() {
    let mut w = world(1);
    supplies(&mut w, 0);
    supplies(&mut w, 1);
    let outside = w.players[USER].position;
    let v = enter(&mut w);
    assert_eq!(cell(&w, CENTRE).furniture, Some(Furniture::Portal));
    assert_eq!(
        v.scene(w.players[USER].house.as_ref().unwrap())
            .iter()
            .filter(|o| o.obj_id == PLOT)
            .count(),
        4
    );
    plot(&mut w, 7, 0);
    assert_eq!(cell(&w, 7).room, Room::Parlour);
    select(&mut w, USER, v.hotspot(7), 0);
    let player = &w.players[USER];
    assert_eq!(player.count_item(ITEM_COINS), 97300);
    assert_eq!(player.count_item(ITEM_PLANK), 3);
    assert_eq!(player.count_item(ITEM_STEEL_NAILS), 3);
    assert_eq!(player.skills.xp[skill_id::CONSTRUCTION], 58);
    let layout = player.house.clone();
    assert_eq!(cell(&w, 7).furniture, Some(Furniture::CrudeChair));
    let save = player.to_save();
    assert_eq!(save.position, outside);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].position, outside);
    assert_eq!(w.players[USER].house, layout);
    assert!(w.players[USER].house_visit.is_none());
    select(&mut w, USER, PORTALS[0], 0);
    let map = inside(&w.players[USER]).unwrap();
    assert!(!map.visit.building);
    let views = map.visit.scene(map.house);
    assert!(views.iter().any(|o| o.obj_id == CRUDE_CHAIR));
    assert!(!views.iter().any(|o| o.obj_id == PLOT));
    let door = map.visit.hotspot(CENTRE);
    select(&mut w, USER, door, 1);
    assert_eq!(w.players[USER].position, outside);
}

#[test]
fn two_owners_are_isolated_and_teleport_restores_world_scenery() {
    let mut w = world(1);
    login(&mut w, "neighbour", 1);
    let a = enter(&mut w);
    select(&mut w, "neighbour", PORTALS[1], 0);
    select(&mut w, "neighbour", PORTALS[1], 2);
    let b = w.players["neighbour"].house_visit.unwrap();
    assert_ne!(a.origin, b.origin);
    let other = b.centre(CENTRE);
    assert!(!w.set_walk_target(USER, other.x, other.y, false));
    let before = w.players["neighbour"].house.clone();
    let sign = b.sign(before.as_ref().unwrap(), 7).unwrap();
    w.object_action(USER, sign.x, sign.y);
    w.dialogue_choice(USER, 0);
    plot(&mut w, 7, 0);
    assert_eq!(w.players["neighbour"].house, before);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    w.chat(USER, "::home");
    w.step_tick();
    assert!(w.players[USER].house_visit.is_none());
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == w.object_list_frame()));
    assert!(!w.set_walk_target(USER, other.x, other.y, false));
}

#[test]
fn workshop_makes_flatpack_without_double_xp_and_chapel_restores_prayer() {
    let mut w = world(45);
    for choice in [0, 1, 1, 2] {
        supplies(&mut w, choice);
    }
    let v = enter(&mut w);
    for (i, kind) in [(7, 2), (11, 3), (17, 0)] {
        plot(&mut w, i, kind);
    }
    select(&mut w, USER, v.hotspot(7), 0);
    select(&mut w, USER, v.hotspot(11), 0);
    assert_eq!(cell(&w, 7).furniture, Some(Furniture::Workbench));
    assert_eq!(cell(&w, 11).furniture, Some(Furniture::OakAltar));
    toggle(&mut w);
    select(&mut w, USER, v.hotspot(7), 0);
    let player = w.players.get_mut(USER).unwrap();
    assert_eq!(player.count_item(8496), 1);
    let xp = player.skills.xp[skill_id::CONSTRUCTION];
    player.prayer_points = 0;
    player.add_item(526, 1);
    let prayer = player.skills.xp[skill_id::PRAYER];
    select(&mut w, USER, v.hotspot(11), 0);
    assert_eq!(w.players[USER].prayer_points, 1);
    select(&mut w, USER, v.hotspot(11), 1);
    assert_eq!(w.players[USER].count_item(526), 0);
    assert_eq!(w.players[USER].skills.xp[skill_id::PRAYER], prayer + 7);
    toggle(&mut w);
    select(&mut w, USER, v.hotspot(17), 0);
    assert_eq!(w.players[USER].count_item(8496), 0);
    assert_eq!(w.players[USER].skills.xp[skill_id::CONSTRUCTION], xp);
    assert_eq!(cell(&w, 17).furniture, Some(Furniture::CrudeChair));
    select(&mut w, USER, v.hotspot(17), 0);
    assert!(cell(&w, 17).furniture.is_none());
}

#[test]
fn payment_site_material_level_and_pack_checks_are_atomic() {
    let mut w = world(1);
    let user = w.players.get_mut(USER).unwrap();
    let exterior = user.position;
    while user.add_item(526, 1) {}
    let original = user.inventory.clone();
    supplies(&mut w, 1);
    assert_eq!(w.players[USER].inventory, original);
    w.object_action(USER, PORTALS[0].x, PORTALS[0].y);
    w.players.get_mut(USER).unwrap().position = p(3300, 3300);
    w.dialogue_choice(USER, 0);
    assert!(w.players[USER].house.is_none());
    let user = w.players.get_mut(USER).unwrap();
    user.position = exterior;
    user.inventory.clear();
    user.add_item(ITEM_COINS, 999);
    select(&mut w, USER, PORTALS[0], 0);
    assert!(w.players[USER].house.is_none());
    w.players.get_mut(USER).unwrap().add_item(ITEM_COINS, 90000);
    supplies(&mut w, 0);
    let v = enter(&mut w);
    let coins = w.players[USER].count_item(ITEM_COINS);
    plot(&mut w, 7, 3);
    assert_eq!(w.players[USER].count_item(ITEM_COINS), coins);
    assert!(w.players[USER].house.as_ref().unwrap().rooms[7].is_none());
    plot(&mut w, 7, 0);
    let player = w.players.get_mut(USER).unwrap();
    player.add_item(ITEM_PLANK, 1);
    player.add_item(ITEM_PLANK, 1);
    player.add_item(ITEM_STEEL_NAILS, 1);
    let pack = player.inventory.clone();
    select(&mut w, USER, v.hotspot(7), 0);
    assert_eq!(w.players[USER].inventory, pack);
    assert!(cell(&w, 7).furniture.is_none());
    let empty = v.centre(0);
    assert!(!w.set_walk_target(USER, empty.x, empty.y, false));
}

#[test]
fn house_music_success_sends_once_and_survives_relogin() {
    use rs2009_protocol::music_tracks;

    let mut w = world(1);
    w.tick_music();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.sessions.insert(USER.into(), tx);
    select(&mut w, USER, PORTALS[0], 0);
    assert!(w.players[USER].house.is_some());
    assert!(!w.players[USER].unlocked_music.contains(&454));
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|frame| frame[0] == music_tracks::UNLOCKS)
    );

    select(&mut w, USER, PORTALS[0], 2);
    assert!(inside(&w.players[USER]).is_some());
    assert!(w.players[USER].unlocked_music.contains(&454));
    let snapshots: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|frame| frame[0] == music_tracks::UNLOCKS)
        .collect();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(
        music_tracks::decode(&snapshots[0][1..]).unwrap(),
        w.players[USER].unlocked_music
    );

    w.leave_house(USER);
    select(&mut w, USER, PORTALS[0], 0);
    assert!(inside(&w.players[USER]).is_some());
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|frame| frame[0] == music_tracks::UNLOCKS)
    );
    let expected = w.players[USER].unlocked_music.clone();
    assert_eq!(w.players[USER].to_save().unlocked_music, expected);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].unlocked_music, expected);
    assert!(w.players[USER].house_visit.is_none());
}

#[test]
fn house_music_rejects_teleblock_and_stale_distant_entry() {
    use rs2009_protocol::music_tracks;

    let mut w = world(1);
    select(&mut w, USER, PORTALS[0], 0);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    w.sessions.insert(USER.into(), tx);
    let before = w.players[USER].unlocked_music.clone();
    let outside = w.players[USER].position;
    w.players.get_mut(USER).unwrap().teleblock_ticks = 10;
    select(&mut w, USER, PORTALS[0], 0);
    assert!(w.players[USER].house_visit.is_none());
    assert_eq!(w.players[USER].position, outside);

    w.players.get_mut(USER).unwrap().teleblock_ticks = 0;
    assert!(w.house_portal(USER, ENTRANCE, PORTALS[0]));
    w.players.get_mut(USER).unwrap().position = p(3300, 3300);
    w.dialogue_choice(USER, 0);
    assert!(w.players[USER].house_visit.is_none());
    assert_eq!(w.players[USER].position, p(3300, 3300));
    assert_eq!(w.players[USER].unlocked_music, before);
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|frame| frame[0] == music_tracks::UNLOCKS)
    );
}
