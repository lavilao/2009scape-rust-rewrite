use super::*;
use crate::skills::xp_for_level;
use rs2009_db::Db;
const USER: &str = "grower";
fn world(level: u8) -> WorldState {
    let mut w = WorldState::new(
        rs2009_config::WorldProps::default(),
        Db::open_in_memory().unwrap(),
    );
    w.props.xp_rates_enabled = false;
    w.login_player(USER, "pw").unwrap();
    let player = p(&mut w);
    player
        .skills
        .add_xp(FARMING, f64::from(xp_for_level(level)), 1.0);
    player.inventory.clear();
    for tool in [RAKE, DIBBER, SPADE, 5340, TROWEL] {
        player.add_item(tool, 1);
    }
    w
}
fn p(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn choose(w: &mut WorldState, a: Action) {
    let actions = &w.players[USER].pending_farm.as_ref().unwrap().actions;
    let choice = actions
        .iter()
        .position(|&act| act == a)
        .unwrap_or_else(|| panic!("missing {a:?} in {actions:?}"));
    w.dialogue_choice(USER, choice as u8);
}
fn tend(w: &mut WorldState, key: u16, a: Action) {
    let pos = site(key).tile;
    p(w).position = pos;
    assert!(w.object_action(USER, pos.x, pos.y));
    choose(w, a);
}
fn npc(w: &mut WorldState, id: u16, a: Action) {
    let n = w.npcs.iter().find(|n| n.npc_id == id).unwrap();
    let (pos, index) = (n.position, n.index);
    p(w).position = pos;
    assert!(w.talk_to(USER, index));
    choose(w, a);
}
#[test]
fn real_inventory_and_saved_potato_patch_survive_logout_then_yield_produce_and_xp() {
    let mut w = world(1);
    for s in SITES {
        assert!(
            w.objects
                .iter()
                .any(|o| o.position == s.tile && o.obj_id == s.obj),
            "{s:?}"
        );
        if s.gardener != 0 {
            assert!(w.npcs.iter().any(|n| n.npc_id == s.gardener), "{s:?}");
        }
    }
    p(&mut w).add_item(5318, 3);
    for _ in 0..3 {
        p(&mut w).add_item(6032, 1);
    }
    tend(&mut w, 708, Action::Rake);
    assert_eq!(count(p(&mut w), 6055), 3);
    tend(&mut w, 708, Action::Compost(6032));
    tend(&mut w, 708, Action::Plant(5318));
    assert_eq!(count(p(&mut w), 5318), 0);
    tend(&mut w, 708, Action::Water);
    assert_eq!(count(p(&mut w), 5339), 1);
    npc(&mut w, 2323, Action::Pay(708));
    assert_eq!(count(p(&mut w), 6032), 0);
    let plot = p(&mut w).farm.plots.get_mut(&708).unwrap();
    assert!(plot.protected && plot.watered && plot.compost == 1);
    assert!(plot.next > now() + 590 && plot.next <= now() + 600);
    // Simulate logging out immediately after planting, and a 40-minute absence.
    plot.next -= 2400;
    let xp = p(&mut w).skills.xp[FARMING];
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    tend(&mut w, 708, Action::Harvest);
    assert_eq!(count(p(&mut w), 1942), 1);
    assert_eq!(p(&mut w).skills.xp[FARMING], xp + 9);
    assert_eq!(p(&mut w).farm.plots[&708].stage, 4);
    w.login_player("neighbour", "pw").unwrap();
    assert!(w.players["neighbour"].farm.plots.is_empty());
}
#[test]
fn clocks_are_bounded_and_flowers_protect_nearby_allotments_after_maturity() {
    let mut farm = Farm::default();
    for key in [708, 710, 712] {
        farm.plots
            .insert(key, growth::plant(crop(5318).unwrap(), 0, 100));
    }
    let mut marigold = growth::plant(crop(5096).unwrap(), 0, 100);
    marigold.protected = true;
    farm.plots.insert(728, marigold);
    farm.plots.get_mut(&712).unwrap().compost = 2;
    growth::advance(&mut farm, 699, || 7);
    assert_eq!(farm.plots[&708].stage, 0);
    growth::advance(&mut farm, 1300, || 7);
    assert_eq!(farm.plots[&708].stage, 2);
    assert_eq!(farm.plots[&710].health, Health::Diseased);
    assert_eq!(farm.plots[&712].health, Health::Healthy);
    growth::advance(&mut farm, 1_000_000_000, || 7);
    assert_eq!(farm.plots[&708].stage, 4);
    assert_eq!(farm.plots[&710].health, Health::Dead);
    assert_eq!(farm.plots[&712].stage, 4);
    assert!(farm.plots.values().all(|p| p.next == 0));
}
#[test]
fn tree_payment_health_check_and_fruit_replenishment() {
    let mut w = world(35);
    p(&mut w).add_item(5496, 1);
    tend(&mut w, 707, Action::Rake);
    tend(&mut w, 707, Action::Plant(5496));
    p(&mut w).add_item(5986, 8);
    npc(&mut w, 2331, Action::Pay(707));
    assert!(!p(&mut w).farm.plots[&707].protected);
    assert_eq!(count(p(&mut w), 5986), 8);
    p(&mut w).add_item(5986, 1);
    npc(&mut w, 2331, Action::Pay(707));
    assert!(p(&mut w).farm.plots[&707].protected);
    assert_eq!(count(p(&mut w), 5986), 0);
    let plot = p(&mut w).farm.plots.get_mut(&707).unwrap();
    assert!(plot.next > now() + 9590);
    plot.next -= 16 * 3600;
    let before = p(&mut w).skills.xp[FARMING];
    tend(&mut w, 707, Action::Check);
    assert_eq!(p(&mut w).skills.xp[FARMING], before + 1200);
    tend(&mut w, 707, Action::Harvest);
    assert_eq!(count(p(&mut w), 1955), 1);
    let farm = &mut p(&mut w).farm;
    assert_eq!(farm.plots[&707].remaining, 5);
    let next = farm.plots[&707].next;
    assert!(next > now() + 2690);
    growth::advance(farm, next, || 0);
    assert_eq!(farm.plots[&707].remaining, 6);
}
#[test]
fn watering_cure_and_fertilising_work_only_on_eligible_plots() {
    let mut w = world(1);
    p(&mut w).add_item(5318, 3);
    tend(&mut w, 708, Action::Rake);
    w.farming_spell(USER, true, false).unwrap();
    assert_eq!(p(&mut w).farm.plots[&708].compost, 0);
    w.farming_spell(USER, true, true).unwrap();
    assert!(w.farming_spell(USER, true, true).is_err());
    tend(&mut w, 708, Action::Plant(5318));
    let farm = &mut p(&mut w).farm;
    assert_eq!(farm.plots[&708].remaining, 5);
    let first = farm.plots[&708].next;
    growth::advance(farm, first, || 0);
    tend(&mut w, 708, Action::Water);
    let farm = &mut p(&mut w).farm;
    growth::advance(farm, first + 600, || 0);
    assert_eq!(farm.plots[&708].stage, 2);
    assert!(!farm.plots[&708].watered);
    growth::advance(farm, first + 1200, || 0);
    assert_eq!(farm.plots[&708].health, Health::Diseased);
    p(&mut w).add_item(6036, 1);
    tend(&mut w, 708, Action::Cure);
    assert_eq!(count(p(&mut w), 229), 1);
    assert_eq!(p(&mut w).farm.plots[&708].health, Health::Healthy);
    assert!(w.farming_spell(USER, false, true).is_err());
}
#[test]
fn seed_to_sapling_and_tool_storage_survive_relogin_and_capacity_checks() {
    let mut w = world(83);
    let pl = p(&mut w);
    pl.add_item(5317, 1);
    pl.add_item(5354, 1);
    let index = |w: &WorldState, id| {
        w.players[USER]
            .inventory
            .iter()
            .position(|s| s.id == id)
            .unwrap() as u8
    };
    assert!(w.use_item_on_item(USER, index(&w, 5317), index(&w, 5354)));
    assert!(w.use_item_on_item(USER, index(&w, 5363), index(&w, 5340)));
    assert_eq!(count(p(&mut w), 5369), 1);
    npc(&mut w, LEPRECHAUN, Action::Store(RAKE));
    assert_eq!(count(p(&mut w), RAKE), 0);
    p(&mut w).farm.seedlings[0].1 = now();
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    npc(&mut w, LEPRECHAUN, Action::Take(RAKE));
    assert_eq!(count(p(&mut w), 5375), 1);
    assert_eq!(count(p(&mut w), RAKE), 1);
    tend(&mut w, 720, Action::Rake);
    tend(&mut w, 720, Action::Plant(5375));
    p(&mut w).add_item(5375, 1);
    tend(&mut w, 722, Action::Rake);
    tend(&mut w, 722, Action::Plant(5375));
    assert_eq!(count(p(&mut w), 5375), 1);
    let farm = &mut p(&mut w).farm;
    let end = farm.plots[&720].next + 11 * 295 * 60;
    growth::advance(farm, end, || 127);
    tend(&mut w, 720, Action::Check);
    assert_eq!(p(&mut w).spirit_tree.unwrap().0, 8338);
    p(&mut w)
        .quests
        .insert(crate::quests::quest_id::TREE_GNOME_VILLAGE, 100);
    assert!(w.object_action(USER, 3059, 3256));
    assert!(p(&mut w).pending_travel.is_some());
    npc(&mut w, LEPRECHAUN, Action::Store(RAKE));
    while p(&mut w).add_item(5350, 1) {}
    npc(&mut w, LEPRECHAUN, Action::Take(RAKE));
    assert_eq!(p(&mut w).farm.tools[&RAKE], 1);
}
#[test]
fn catalogue_has_unique_keys_and_every_crop_can_grow_in_an_existing_patch() {
    for (i, s) in SITES.iter().enumerate() {
        assert!(SITES[..i]
            .iter()
            .all(|prev| prev.key != s.key && prev.tile != s.tile));
    }
    for (i, c) in CROPS.iter().enumerate() {
        assert!(CROPS[..i].iter().all(|prev| prev.seed != c.seed));
        let s = SITES.iter().find(|s| s.kind == c.kind).unwrap();
        let mut farm = Farm::default();
        farm.plots.insert(s.key, growth::plant(c, 0, 100));
        growth::advance(
            &mut farm,
            100 + c.kind.minutes() * 60 * u64::from(c.stages),
            || 127,
        );
        assert_eq!(farm.plots[&s.key].stage, c.stages);
    }
}
#[test]
fn banked_seedlings_mature_one_at_a_time_and_preserve_tab_assignment() {
    let mut w = world(1);
    let player = p(&mut w);
    player.farm.seedlings = vec![(5364, 100), (5364, 200)];
    player.bank.push(ItemStack {
        id: 5364,
        amount: 2,
    });
    player.bank_settings.assigned.insert(5364, 2);
    assert!(refresh(player, 100));
    assert_eq!(
        player.bank[0],
        ItemStack {
            id: 5364,
            amount: 1
        }
    );
    assert_eq!(
        player.bank[1],
        ItemStack {
            id: 5370,
            amount: 1
        }
    );
    assert_eq!(player.bank_settings.assigned[&5370], 2);
    assert!(!refresh(player, 199));
    assert!(refresh(player, 200));
    assert_eq!(
        player.bank,
        vec![ItemStack {
            id: 5370,
            amount: 2
        }]
    );
    assert!(!player.bank_settings.assigned.contains_key(&5364));
    assert!(player.farm.seedlings.is_empty());
}
#[test]
fn a_sealed_bin_matures_offline_and_requires_a_bucket_for_each_scoop() {
    let mut w = world(1);
    let (id, tile) = compost::bins().next().unwrap();
    p(&mut w).position = tile;
    for _ in 0..15 {
        p(&mut w).add_item(2114, 1);
    }
    let use_bin = |w: &mut WorldState, a| {
        assert!(w.object_action(USER, tile.x, tile.y));
        choose(w, a);
    };
    use_bin(&mut w, Action::Fill(2114));
    assert_eq!(count(p(&mut w), 2114), 0);
    use_bin(&mut w, Action::Seal);
    let end = p(&mut w).farm.bins[&id].ready;
    assert!(end > now() + 34 * 60 && end <= now() + 50 * 60);
    assert!(compost::menu(p(&mut w), id, end - 1).2.is_empty());
    p(&mut w).farm.bins.get_mut(&id).unwrap().ready = now();
    use_bin(&mut w, Action::Scoop(6034));
    assert_eq!(p(&mut w).farm.bins[&id].amount, 15);
    p(&mut w).add_item(1925, 1);
    use_bin(&mut w, Action::Scoop(6034));
    assert_eq!(p(&mut w).farm.bins[&id].amount, 14);
    assert_eq!(count(p(&mut w), 6034), 1);
}
