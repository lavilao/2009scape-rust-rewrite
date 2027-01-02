use super::*;
use crate::skills::xp_for_level;
use packets::item_action::SUMMON;
use rs2009_db::Db;
use tokio::sync::mpsc::unbounded_channel;

const NAME: &str = "summoner";
fn world(level: u8) -> WorldState {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.props.xp_rates_enabled = false;
    w.login_player(NAME, "pw").unwrap();
    w.add_player_xp(NAME, SUMMONING, xp_for_level(level).into());
    let user = owner(&mut w);
    user.inventory.clear();
    user.position = p(2925, 3443);
    w
}
fn owner(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(NAME).unwrap()
}
fn click(w: &mut WorldState, id: u16) {
    let slot = w.players[NAME]
        .inventory
        .iter()
        .position(|s| s.id == id)
        .unwrap();
    assert!(w.item_action(NAME, slot as u8, SUMMON));
}
fn craft(w: &mut WorldState, which: u8, scrolls: bool) {
    let pos = SITES[0];
    assert!(w.object_action(NAME, pos.x, pos.y));
    w.dialogue_choice(NAME, u8::from(scrolls));
    if which >= 3 {
        w.dialogue_choice(NAME, 3);
    }
    w.dialogue_choice(NAME, which % 3);
}
fn supplies(w: &mut WorldState, r: &Recipe, n: u32) {
    let user = owner(w);
    for (id, count) in [(POUCH, n), (SHARDS, n * r.shards), (r.charm, n)] {
        assert!(user.add_item(id, count));
    }
    for _ in 0..n {
        assert!(user.add_item(r.ingredient, 1));
    }
}
fn monster(w: &mut WorldState) -> u16 {
    let pos = w.players[NAME].position;
    let n = w.npcs.iter_mut().find(|n| n.npc_id == 100).unwrap();
    n.position = p(pos.x + 1, pos.y);
    n.spawn = n.position;
    n.hp = 25;
    n.wander_radius = 0;
    let index = n.index;
    assert!(w.attack_npc(NAME, index));
    index
}

#[test]
fn obelisk_to_howl_follow_and_expire() {
    let mut w = world(1);
    let (tx, mut rx) = unbounded_channel();
    assert!(w.attach_session(NAME, tx));
    supplies(&mut w, &RECIPES[0], 2);
    craft(&mut w, 0, false);
    craft(&mut w, 0, false);
    craft(&mut w, 0, true);
    assert_eq!(w.players[NAME].skills.xp[SUMMONING], 9);
    assert_eq!(w.players[NAME].summoning.tenths, 7);
    assert_eq!(w.players[NAME].count_item(WOLF.pouch), 1);
    assert_eq!(w.players[NAME].count_item(WOLF.scroll), 10);
    click(&mut w, WOLF.pouch);
    let f = w.players[NAME].follower.as_ref().unwrap();
    let index = f.index;
    let first = f.pos;
    assert_eq!(f.until, 600);
    let frame = w.npc_list_frame_for(first);
    assert!(packets::decode_npc_list(&frame[1..])
        .unwrap()
        .contains(&f.view()));
    assert!(!w.attack_npc(NAME, index));
    owner(&mut w).position = p(2925, 3445);
    w.step_tick();
    let f = w.players[NAME].follower.as_ref().unwrap();
    assert_ne!(f.pos, first);
    assert_eq!(chebyshev(&f.pos, &w.players[NAME].position), 1);
    click(&mut w, WOLF.scroll);
    assert_eq!(w.players[NAME].count_item(WOLF.scroll), 10);
    let enemy = monster(&mut w);
    click(&mut w, WOLF.scroll);
    assert!(w.players[NAME].combat_target.is_none());
    assert!(w
        .npcs
        .iter()
        .find(|n| n.index == enemy)
        .unwrap()
        .target
        .is_none());
    assert_eq!(w.players[NAME].count_item(WOLF.scroll), 9);
    assert_eq!(w.players[NAME].follower.as_ref().unwrap().energy, 57);
    w.tick_count = 599;
    w.step_tick();
    assert!(w.players[NAME].follower.is_none());
    let mut removed = 0;
    while let Ok(f) = rx.try_recv() {
        if f == packets::encode_npc_remove(index) {
            removed += 1;
        }
    }
    assert_eq!(removed, 1);
}

#[test]
fn recipe_table_and_drops_are_reachable() {
    let mut w = world(99);
    for id in [4472, 6971] {
        assert!(w
            .npcs
            .iter()
            .any(|n| n.npc_id == id && SITES.iter().any(|site| chebyshev(site, &n.position) <= 2)));
        let shop = &crate::shops::shops()[crate::shops::shop_of_npc(id).unwrap()];
        assert!(shop.item(POUCH).is_some() && shop.item(SHARDS).is_some());
    }
    assert!(crate::world::roll_npc_drops(96).contains(&(2859, 1)));
    assert!(crate::world::roll_npc_drops(41).contains(&(2138, 1)));
    let mut loot = vec![];
    for roll in 0..100 {
        drops(82, roll, &mut loot);
    }
    assert_eq!(loot.len(), 65);
    for (idx, r) in RECIPES.iter().enumerate() {
        assert!(loot.contains(&(r.charm, 1)));
        assert!(Player::stackable(r.kind.scroll));
        assert!(!Player::stackable(r.kind.pouch));
        supplies(&mut w, r, 1);
        craft(&mut w, idx as u8, false);
        assert_eq!(w.players[NAME].count_item(r.kind.pouch), 1);
        craft(&mut w, idx as u8, true);
        assert_eq!(w.players[NAME].count_item(r.kind.scroll), 10);
    }
}

#[test]
fn crafting_rechecks_location_level_and_supplies_and_carries_fractional_xp() {
    let mut w = world(1);
    supplies(&mut w, &RECIPES[1], 1);
    let original = w.players[NAME].inventory.clone();
    craft(&mut w, 1, false);
    craft(&mut w, 0, false);
    assert_eq!(w.players[NAME].inventory, original);
    owner(&mut w).add_item(2859, 1);
    w.object_action(NAME, SITES[0].x, SITES[0].y);
    w.dialogue_choice(NAME, 0);
    owner(&mut w).position = p(3000, 3000);
    w.dialogue_choice(NAME, 0);
    assert_eq!(w.players[NAME].count_item(2859), 1);
    owner(&mut w).inventory.clear();
    owner(&mut w).position = p(2925, 3443);
    supplies(&mut w, &RECIPES[0], 5);
    craft(&mut w, 0, false);
    click(&mut w, WOLF.pouch);
    w.logout_player(NAME).unwrap();
    w.login_player(NAME, "pw").unwrap();
    assert!(w.players[NAME].follower.is_none());
    assert_eq!(w.players[NAME].summoning.tenths, 8);
    for _ in 0..4 {
        craft(&mut w, 0, false);
    }
    assert_eq!(w.players[NAME].skills.xp[SUMMONING], 24);
    assert_eq!(w.players[NAME].summoning.tenths, 0);
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = 5.;
    supplies(&mut w, &RECIPES[0], 1);
    craft(&mut w, 0, false);
    assert_eq!(w.players[NAME].skills.xp[SUMMONING], 48);
}

#[test]
fn burden_capacity_scroll_validation_full_pack_and_logout() {
    let mut w = world(52);
    let user = owner(&mut w);
    user.run_energy = 0;
    for id in [BIRD.pouch, WOLF.pouch, BIRD.scroll, WOLF.scroll] {
        user.add_item(id, 1);
    }
    click(&mut w, BIRD.pouch);
    click(&mut w, WOLF.pouch);
    click(&mut w, WOLF.scroll);
    assert_eq!(w.players[NAME].count_item(WOLF.pouch), 1);
    assert_eq!(w.players[NAME].count_item(WOLF.scroll), 1);
    click(&mut w, BIRD.scroll);
    assert!(w.players[NAME].run_energy > 0);
    assert_eq!(w.players[NAME].count_item(BIRD.scroll), 0);
    for _ in 0..13 {
        owner(&mut w).add_item(526, 1);
        w.chat(NAME, "::summon store 3");
    }
    assert_eq!(w.players[NAME].summoning.cargo.len(), 12);
    assert_eq!(w.players[NAME].count_item(526), 1);
    while owner(&mut w).add_item(590, 1) {}
    w.logout_player(NAME).unwrap();
    w.login_player(NAME, "pw").unwrap();
    assert!(w.players[NAME].follower.is_none());
    assert_eq!(w.players[NAME].summoning.cargo.len(), 12);
    remove_items(owner(&mut w), 590, 25);
    w.chat(NAME, "::summon take");
    w.chat(NAME, "::summon take");
    assert_eq!(w.players[NAME].count_item(526), 13);
    assert!(w.players[NAME].summoning.cargo.is_empty());
}

#[test]
fn pets_hunger_growth_feeding_and_persistence() {
    let mut w = world(1);
    owner(&mut w).add_item(995, 200);
    for (species, command, food) in [
        (Species::Cat, "::summon cat", 317),
        (Species::Dog, "::summon dog", 2132),
    ] {
        w.chat(NAME, command);
        assert_eq!(
            w.players[NAME].follower.as_ref().unwrap().npc,
            species.model(0)
        );
        species.pet(owner(&mut w)).as_mut().unwrap().age = ADULT - 1;
        w.step_tick();
        let f = w.players[NAME].follower.as_ref().unwrap();
        assert_eq!(f.npc, species.model(ADULT));
        let index = f.index;
        assert!(w.talk_to(NAME, index));
        w.dialogue_choice(NAME, 0);
        assert_eq!(species.pet(owner(&mut w)).unwrap().hunger, 1);
        species.pet(owner(&mut w)).as_mut().unwrap().hunger = STARVING - 1;
        w.step_tick();
        assert!(w.players[NAME].follower.is_none());
        w.chat(NAME, command);
        assert!(w.players[NAME].follower.is_none());
        owner(&mut w).add_item(food, 1);
        w.chat(NAME, command);
        assert_eq!(w.players[NAME].count_item(food), 0);
        assert_eq!(species.pet(owner(&mut w)).unwrap().hunger, 0);
        w.logout_player(NAME).unwrap();
        w.login_player(NAME, "pw").unwrap();
        assert!(w.players[NAME].follower.is_none());
        assert_eq!(species.pet(owner(&mut w)).unwrap().age, ADULT);
    }
    assert_eq!(w.players[NAME].count_item(995), 0);
}

#[test]
fn combat_assist_requires_multi_and_uses_world_death_path() {
    let mut w = world(4);
    owner(&mut w).add_item(FOWL.pouch, 1);
    owner(&mut w).add_item(FOWL.scroll, 2);
    click(&mut w, FOWL.pouch);
    monster(&mut w);
    click(&mut w, FOWL.scroll);
    assert_eq!(w.players[NAME].count_item(FOWL.scroll), 2);
    owner(&mut w).position = p(3222, 3648);
    w.tick_followers();
    let index = monster(&mut w);
    w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 4;
    click(&mut w, FOWL.scroll);
    click(&mut w, FOWL.scroll);
    assert_eq!(w.players[NAME].count_item(FOWL.scroll), 1);
    let (tx, mut rx) = unbounded_channel();
    w.attach_session(NAME, tx);
    while rx.try_recv().is_ok() {}
    w.step_tick();
    let emitted: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let hit = emitted
        .iter()
        .find_map(|f| {
            (f[0] == packets::OPCODE_NPC_HIT)
                .then(|| packets::NpcHit::decode(&f[1..]))
                .flatten()
        })
        .unwrap();
    assert_eq!((hit.index, hit.generation, hit.health), (index, 0, 0));
    assert!(
        hit.secondary.is_some(),
        "owner and familiar FIFO hits share primary/secondary"
    );
    assert_eq!(
        u16::from(hit.primary.0) + u16::from(hit.secondary.unwrap().0),
        4
    );
    let sounds: Vec<_> = emitted
        .into_iter()
        .filter(|f| f[0] == packets::OPCODE_POSITIONAL_EFFECT)
        .map(|f| packets::PositionalEffect::decode(&f[1..]).unwrap().sound)
        .collect();
    assert!(
        sounds.ends_with(&[472, 471]),
        "familiar impact hurt then death: {sounds:?}"
    );
    assert_eq!(sounds.iter().filter(|&&s| s == 471).count(), 1);
    let n = w.npcs.iter().find(|n| n.index == index).unwrap();
    assert!(!n.alive());
    assert_eq!(
        w.ground_items
            .iter()
            .filter(|drop| drop.item_id == 526 && drop.position == n.position)
            .count(),
        1
    );
}

#[test]
fn follower_visibility_and_dialogues_are_scoped_to_the_owner() {
    let mut w = world(1);
    w.login_player("guest", "pw").unwrap();
    let (tx, mut rx) = unbounded_channel();
    w.attach_session("guest", tx);
    owner(&mut w).add_item(WOLF.pouch, 1);
    click(&mut w, WOLF.pouch);
    let index = w.players[NAME].follower.as_ref().unwrap().index;
    assert!(
        packets::decode_npc_list(&w.npc_list_frame_for(w.players["guest"].position)[1..])
            .unwrap()
            .iter()
            .all(|n| n.index != index)
    );
    w.players.get_mut("guest").unwrap().position = p(2925, 3444);
    w.tick_followers();
    let update = packets::encode_npc_update(&w.players[NAME].follower.as_ref().unwrap().view());
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == update));
    assert!(!w.talk_to("guest", index));
    assert!(w.talk_to(NAME, index));
    w.players.get_mut("guest").unwrap().position.plane = 1;
    w.tick_followers();
    assert!(
        std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == packets::encode_npc_remove(index))
    );
    w.chat(NAME, "::summon dismiss");
    owner(&mut w).add_item(WOLF.pouch, 1);
    click(&mut w, WOLF.pouch);
    w.dialogue_choice(NAME, 2);
    assert!(w.players[NAME].follower.is_some());
    assert!(w.talk_to(NAME, index));
    w.dialogue_choice(NAME, 2);
    assert!(w.players[NAME].follower.is_none());
}

#[test]
fn assist_returns_explicit_zero_and_positive_impacts() {
    let mut w = world(4);
    owner(&mut w).add_item(FOWL.pouch, 1);
    click(&mut w, FOWL.pouch);
    owner(&mut w).position = p(3222, 3648);
    w.tick_followers();
    let index = monster(&mut w);
    let npc = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
    let player = w.players.get_mut(NAME).unwrap();
    let hit = assist(player, npc, 10, 0).unwrap();
    assert_eq!(hit.damage, 0);
    assert!(hit.message.is_none());
    assert_eq!(hit.npc_id, FOWL.npc);
    assert!(
        assist(player, npc, 11, 1).is_none(),
        "cooldown is not an impact"
    );
    let hit = assist(player, npc, 14, 2).unwrap();
    assert_eq!(hit.damage, 2);
    assert!(hit.message.is_some());
}

#[test]
fn combat_level_summoning_usage_excludes_pets_and_empty_pouches() {
    let mut w = world(99);
    assert!(!using_summoning(&w.players[NAME]));
    let pos = owner(&mut w).position;
    for (kind, expected) in [
        (Kind::Pet(Species::Cat), false),
        (Kind::Pet(Species::Dog), false),
        (Kind::Spirit(&RECIPES[0]), true),
    ] {
        owner(&mut w).follower = Some(Follower {
            index: 30000,
            npc: 6829,
            pos,
            kind,
            until: 100,
            energy: 60,
            next_cast: 0,
            next_hit: 0,
            strike: None,
            viewers: HashSet::new(),
        });
        assert_eq!(using_summoning(&w.players[NAME]), expected);
    }
    owner(&mut w).follower = None;
    assert!(!using_summoning(&w.players[NAME]));
}
