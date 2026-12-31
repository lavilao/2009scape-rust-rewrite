use super::*;
use crate::skills::xp_for_level;
use rs2009_config::WorldProps;
use rs2009_db::{saves::ItemStack, Db};
use rs2009_protocol::packets::{
    self,
    skill_id::{MAGIC, SMITHING},
};
use tokio::sync::mpsc;

const USER: &str = "wizard";
fn world(level: u8) -> WorldState {
    let mut w = WorldState::new(WorldProps::default(), Db::open_in_memory().unwrap());
    w.terrain = None;
    w.props.xp_rates_enabled = false;
    w.login_player(USER, "pw").unwrap();
    player(&mut w)
        .skills
        .add_xp(MAGIC, f64::from(xp_for_level(level)), 1.0);
    player(&mut w).inventory.clear();
    w
}
fn player(w: &mut WorldState) -> &mut Player {
    w.players.get_mut(USER).unwrap()
}
fn pack(w: &mut WorldState, items: &[(u16, u32)]) {
    let p = player(w);
    p.inventory.clear();
    for &(id, n) in items {
        assert!(p.add_item(id, n));
    }
}
fn cast(w: &mut WorldState, command: &str) {
    w.chat(USER, &format!("::spell {command}"));
}
fn scenery_action(w: &mut WorldState, id: u16) {
    let (_, pos) = scenery().find(|&(obj, _)| obj == id).unwrap();
    player(w).position = pos;
    assert!(w.object_action(USER, pos.x, pos.y));
}

#[test]
fn teleport_checks_level_runes_and_teleblock_before_moving_and_paying() {
    let mut w = world(24);
    let start = w.players[USER].position;
    pack(&mut w, &[(554, 1), (556, 3), (563, 1)]);
    cast(&mut w, "Varrock");
    assert_eq!(w.players[USER].position, start);
    assert_eq!(w.players[USER].count_item(563), 1);
    player(&mut w)
        .skills
        .add_xp(MAGIC, f64::from(xp_for_level(25) - xp_for_level(24)), 1.0);
    player(&mut w).teleblock_ticks = 1;
    cast(&mut w, "Varrock");
    assert_eq!(w.players[USER].position, start);
    assert_eq!(w.players[USER].count_item(563), 1);
    w.step_tick();
    player(&mut w).inventory.pop();
    cast(&mut w, "Varrock");
    assert_eq!(w.players[USER].position, start);
    assert_eq!(w.players[USER].count_item(556), 3);
    player(&mut w).add_item(563, 1);
    let (tx, mut rx) = mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    cast(&mut w, "Varrock");
    let p = &w.players[USER];
    assert_eq!(
        p.position,
        Position {
            x: 3213,
            y: 3424,
            plane: 0
        }
    );
    assert!(p.inventory.is_empty());
    assert_eq!(p.skills.xp[MAGIC], xp_for_level(25) + 35);
    let frames: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(frames.contains(&packets::encode_player_pos(3213, 3424, 0)));
    assert!(frames.contains(&packets::encode_inventory(&[])));
}

#[test]
fn standard_destinations_require_their_quests_and_cooldown() {
    let mut w = world(58);
    for (name, x, y, quest) in [
        ("Lumbridge", 3221, 3219, None),
        ("Falador", 2965, 3378, None),
        ("Camelot", 2758, 3478, None),
        ("Ardougne", 2662, 3307, Some(q::PLAGUE_CITY)),
        ("Watchtower", 2549, 3112, Some(q::WATCHTOWER)),
    ] {
        let costs = SPELLS[lookup(name).unwrap()].runes;
        pack(&mut w, costs);
        if let Some(id) = quest {
            cast(&mut w, name);
            assert_eq!(w.players[USER].count_item(563), 2);
            player(&mut w).quests.insert(id, STAGE_COMPLETE);
            if id == q::PLAGUE_CITY {
                // Completion alone no longer teaches the spell.
                cast(&mut w, name);
                assert_eq!(w.players[USER].count_item(563), 2);
                assert!(player(&mut w).add_item(1505, 1));
                assert!(w.item_action(USER, 2, packets::item_action::READ));
            }
        }
        cast(&mut w, name);
        assert_eq!(w.players[USER].position, Position { x, y, plane: 0 });
        assert!(w.players[USER].inventory.is_empty());
        pack(&mut w, costs);
        cast(&mut w, name);
        assert!(!w.players[USER].inventory.is_empty());
        w.tick_count += 5;
    }
}

#[test]
fn high_alchemy_converts_exactly_one_item_and_rolls_back_bad_targets_and_overflow() {
    let mut w = world(55);
    w.item_defs = ItemDefs::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../game/data/item_configs.json"
    )))
    .unwrap();
    pack(&mut w, &[(554, 5), (561, 1), (1333, 1), (995, 10)]);
    let before = w.players[USER].inventory.clone();
    for invalid in [
        "High Alchemy 3:1277",
        "High Alchemy 4:995",
        "High Alchemy 0",
        "High Alchemy 29",
    ] {
        cast(&mut w, invalid);
        assert_eq!(w.players[USER].inventory, before);
        assert_eq!(w.players[USER].skills.xp[MAGIC], xp_for_level(55));
    }
    cast(&mut w, "High Alchemy 3:1333");
    assert_eq!(
        w.players[USER].inventory,
        [ItemStack {
            id: 995,
            amount: 15370
        }]
    );
    assert_eq!(w.players[USER].skills.xp[MAGIC], xp_for_level(55) + 65);
    w.tick_count += 5;
    player(&mut w).equipment.push(ItemStack {
        id: 1387,
        amount: 1,
    });
    pack(&mut w, &[(1277, 1), (561, 1), (995, u32::MAX)]);
    let before = w.players[USER].inventory.clone();
    cast(&mut w, "lowalch 1");
    assert_eq!(w.players[USER].inventory, before);
    player(&mut w).inventory.pop();
    cast(&mut w, "lowalch 1");
    assert_eq!(
        w.players[USER].inventory,
        [ItemStack {
            id: 995,
            amount: 10
        }]
    );
}

#[test]
fn superheat_enchant_and_charge_orb_validate_inputs_and_proximity() {
    let mut w = world(66);
    pack(&mut w, &[(440, 1), (453, 2), (554, 4), (561, 1)]);
    cast(&mut w, "Superheat 1");
    assert_eq!(w.players[USER].count_item(561), 1);
    player(&mut w)
        .skills
        .add_xp(SMITHING, f64::from(xp_for_level(30)), 1.0);
    cast(&mut w, "Superheat 1");
    assert_eq!(
        w.players[USER].inventory,
        [ItemStack {
            id: 2353,
            amount: 1
        }]
    );
    assert!(w.players[USER].skills.xp[SMITHING] > xp_for_level(30));
    w.tick_count += 5;
    pack(&mut w, &[(1637, 1), (564, 1), (555, 1)]);
    cast(&mut w, "Enchant 1 1:1637");
    assert_eq!(w.players[USER].count_item(2550), 1);
    for (orb, rune, object, result) in [
        ("Air Orb", 556, 2152, 573),
        ("Earth Orb", 557, 29415, 575),
        ("Fire Orb", 554, 2153, 569),
        ("Water Orb", 555, 2151, 571),
    ] {
        w.tick_count += 5;
        pack(&mut w, &[(567, 1), (564, 3), (rune, 30)]);
        cast(&mut w, orb);
        assert_eq!(w.players[USER].count_item(567), 1);
        scenery_action(&mut w, object);
        assert_eq!(
            w.players[USER].inventory,
            [ItemStack {
                id: result,
                amount: 1
            }]
        );
    }
}

#[test]
fn changing_spellbooks_checks_unlocks_updates_native_session_and_persists() {
    let mut w = world(99);
    scenery_action(&mut w, 6552);
    assert_eq!(w.players[USER].spellbook, STANDARD);
    player(&mut w)
        .quests
        .insert(q::DESERT_TREASURE, STAGE_COMPLETE);
    scenery_action(&mut w, 6552);
    assert_eq!(w.players[USER].spellbook, ANCIENT);
    pack(&mut w, &[(554, 1), (556, 1), (563, 2)]);
    cast(&mut w, "Paddewwa");
    assert_eq!(
        w.players[USER].position,
        Position {
            x: 3098,
            y: 9882,
            plane: 0
        }
    );
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == [OPCODE_BOOK, ANCIENT]));
    player(&mut w)
        .quests
        .insert(q::LUNAR_DIPLOMACY, STAGE_COMPLETE);
    scenery_action(&mut w, 17010);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == [OPCODE_BOOK, LUNAR]));
    pack(&mut w, &[(229, 1), (9075, 1), (555, 3), (554, 1)]);
    cast(&mut w, "Humidify");
    assert_eq!(w.players[USER].count_item(227), 1);
    scenery_action(&mut w, 17010);
    assert_eq!(w.players[USER].spellbook, STANDARD);
}

#[test]
fn elemental_tiers_use_fixed_max_hits_and_charge_one_cast() {
    let mut w = world(99);
    for (tier, max_hits) in [
        ("Strike", [2, 4, 6, 8]),
        ("Bolt", [9, 10, 11, 12]),
        ("Blast", [13, 14, 15, 16]),
        ("Wave", [17, 18, 19, 20]),
    ] {
        for (element, expected) in ["Wind", "Water", "Earth", "Fire"].into_iter().zip(max_hits) {
            let name = format!("{element} {tier}");
            let index = lookup(&name).unwrap() as u8;
            pack(&mut w, super::super::spell_runes(index));
            cast(&mut w, &name);
            assert_eq!(w.players[USER].spell, index);
            let (_, max) = combat(player(&mut w), index, 1, 0).unwrap();
            assert_eq!(max, expected);
            assert!(w.players[USER].inventory.is_empty());
            assert!(combat(player(&mut w), index, 1, 5).is_err());
        }
    }
    let index = lookup("fire wave").unwrap() as u8;
    assert_eq!(
        super::super::spell_runes(index),
        &[(565, 1), (554, 7), (556, 5)]
    );
}

#[test]
fn combat_tick_applies_timed_curse_and_bind_then_stops_when_out_of_runes() {
    let mut w = world(80);
    let npc = w.npcs.iter_mut().find(|n| n.npc_id == 1).unwrap();
    npc.hp = 100;
    npc.wander_cooldown = 200;
    let (id, pos) = (npc.index, npc.position);
    player(&mut w).position = Position {
        x: pos.x + 3,
        ..pos
    };
    for (name, ticks) in [("Curse", 0), ("Bind", 9), ("Snare", 17), ("Entangle", 25)] {
        pack(&mut w, SPELLS[lookup(name).unwrap()].runes);
        cast(&mut w, name);
        assert!(w.attack_npc(USER, id));
        w.step_tick();
        assert!(w.players[USER].inventory.is_empty());
        assert_eq!(w.players[USER].combat_target, None);
        assert_eq!(w.players[USER].spell, u8::MAX);
        if ticks == 0 {
            assert_eq!(w.hexes[&id].defence, 5);
        } else {
            assert_eq!(w.hexes[&id].frozen_until, w.tick_count + ticks);
        }
        for _ in 0..ticks.max(5) {
            w.step_tick();
        }
    }
    while w.tick_count < 101 {
        w.step_tick();
    }
    assert!(!w.hexes.contains_key(&id));
    pack(&mut w, &[(556, 1), (558, 1)]);
    cast(&mut w, "wind");
    assert!(w.attack_npc(USER, id));
    for _ in 0..6 {
        w.step_tick();
    }
    let p = &w.players[USER];
    assert!(p.inventory.is_empty());
    assert_eq!(p.combat_target, None);
    assert_eq!(p.position.x, pos.x + 3);
    assert_eq!(p.skills.xp[skill_id::ATTACK], 0);
}

#[test]
fn ancient_impacts_apply_poison_attack_drain_healing_and_ice_lock() {
    let mut w = world(99);
    let npc = &mut w.npcs[0];
    let p = w.players.get_mut(USER).unwrap();
    p.current_hp = 1;
    for name in ["Smoke Blitz", "Shadow Burst", "Blood Rush", "Ice Barrage"] {
        impact(p, npc, SPELLS[lookup(name).unwrap()], 12, 10, &mut w.hexes);
    }
    assert_eq!(npc.poison_severity, 20);
    assert_eq!(npc.poison_owner, Some(p.uid));
    assert_eq!(w.hexes[&npc.index].attack, 10);
    assert_eq!(w.hexes[&npc.index].frozen_until, 42);
    assert_eq!(p.current_hp, 4);
}

#[test]
fn applying_a_second_curse_does_not_refresh_the_first() {
    let mut w = world(99);
    let npc = &mut w.npcs[0];
    let p = w.players.get_mut(USER).unwrap();
    for (name, tick) in [("Stun", 10), ("Weaken", 20)] {
        impact(p, npc, SPELLS[lookup(name).unwrap()], 0, tick, &mut w.hexes);
    }
    let h = w.hexes.get_mut(&npc.index).unwrap();
    assert!(h.active(110));
    assert_eq!((h.attack, h.strength), (0, 5));
    assert!(!h.active(120));
}

#[test]
fn elemental_audio_matches_reference_ids_and_euclidean_impact_delays() {
    let from = Position {
        x: 3200,
        y: 3200,
        plane: 0,
    };
    for (name, sound) in [
        ("Wind Strike", 220),
        ("Wind Bolt", 218),
        ("Wind Blast", 216),
        ("Wind Wave", 222),
        ("Water Strike", 211),
        ("Water Bolt", 209),
        ("Water Blast", 207),
        ("Water Wave", 213),
        ("Earth Strike", 132),
        ("Earth Bolt", 130),
        ("Earth Blast", 128),
        ("Earth Wave", 134),
        ("Fire Strike", 160),
        ("Fire Bolt", 157),
        ("Fire Blast", 155),
        ("Fire Wave", 162),
    ] {
        let spell = SPELLS[lookup(name).unwrap()];
        for (dx, dy, delay) in [
            (0, 0, 50),
            (1, 0, 80),
            (2, 0, 80),
            (2, 2, 110),
            (3, 4, 140),
            (10, 10, 290),
        ] {
            let target = Position {
                x: from.x + dx,
                y: from.y + dy,
                ..from
            };
            let action = combat_audio(spell, from, target, true).unwrap();
            assert_eq!(
                (action.sequence, action.cast_sound, action.impact_sound),
                (711, sound, sound + 1)
            );
            assert_eq!(
                (action.cast_delay, action.impact_delay, action.repeats),
                (20, delay, 1)
            );
            let splash = combat_audio(spell, target, from, false).unwrap();
            assert_eq!(splash.impact_sound, 227);
            assert_eq!(splash.impact_delay, delay);
        }
    }
    assert!(combat_audio(SPELLS[lookup("Varrock").unwrap()], from, from, true).is_none());
}

fn positional_frames(rx: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<packets::PositionalEffect> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|frame| frame[0] == packets::OPCODE_POSITIONAL_EFFECT)
        .map(|frame| packets::PositionalEffect::decode(&frame[1..]).unwrap())
        .collect()
}

#[test]
fn native_elemental_cast_emits_once_and_impact_waits_for_visual_tick() {
    let mut w = world(99);
    let npc = w.npcs.iter_mut().find(|n| n.npc_id == 1).unwrap();
    npc.hp = 100;
    npc.wander_cooldown = 200;
    let (id, pos) = (npc.index, npc.position);
    player(&mut w).position = Position {
        x: pos.x + 2,
        y: pos.y + 2,
        ..pos
    };
    let caster = player(&mut w).position;
    let (tx, mut rx) = mpsc::unbounded_channel();
    w.attach_session(USER, tx);
    let _ = std::iter::from_fn(|| rx.try_recv().ok()).count();
    pack(&mut w, &[(556, 1), (558, 1)]);
    cast(&mut w, "Wind Strike");
    assert!(w.attack_npc(USER, id));
    w.step_tick();
    let frames: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(
        frames
            .iter()
            .filter(|frame| frame[0] == packets::OPCODE_SPELL_ANIMATION)
            .count(),
        1
    );
    assert!(frames.contains(&packets::encode_spell_animation(711)));
    let sounds: Vec<_> = frames
        .iter()
        .filter(|frame| frame[0] == packets::OPCODE_POSITIONAL_EFFECT)
        .map(|frame| packets::PositionalEffect::decode(&frame[1..]).unwrap())
        .collect();
    assert_eq!(sounds, [positional_effect(220, caster)]);
    assert!(!frames.iter().any(|frame| matches!(
        frame[0],
        packets::OPCODE_SPELL_SEQUENCE | packets::OPCODE_PLAYER_SEQUENCE
    )));
    let hit = w.spell_hits.last().unwrap().clone();
    player(&mut w).combat_target = None;
    while w.tick_count < hit.at - 2 {
        w.step_tick();
        assert!(positional_frames(&mut rx).is_empty());
    }
    w.step_tick();
    assert_eq!(w.npcs.iter().find(|n| n.index == id).unwrap().hp, 100);
    assert_eq!(
        positional_frames(&mut rx),
        [positional_effect(
            if hit.damage > 0 { 221 } else { 227 },
            pos
        )]
    );
    for _ in 0..4 {
        w.step_tick();
    }
    let hurt = vec![packets::PositionalEffect {
        delay: 0,
        ..positional_effect(513, pos)
    }];
    assert_eq!(positional_frames(&mut rx), hurt);
}

fn launch_at_distance(distance: u16) -> (WorldState, u16, PendingHit) {
    launch_with_hitpoints(distance, 100)
}

fn launch_with_hitpoints(distance: u16, hp: i16) -> (WorldState, u16, PendingHit) {
    let mut w = world(99);
    let npc = w.npcs.iter_mut().find(|n| n.npc_id == 1).unwrap();
    npc.hp = hp;
    npc.wander_cooldown = 200;
    let (id, pos) = (npc.index, npc.position);
    w.npcs.retain(|npc| npc.index == id);
    player(&mut w).position = Position {
        x: pos.x + distance,
        ..pos
    };
    pack(&mut w, &[(556, 1), (558, 1)]);
    cast(&mut w, "Wind Strike");
    assert!(w.attack_npc(USER, id));
    w.step_tick();
    let hit = w.spell_hits.last().unwrap().clone();
    (w, id, hit)
}

#[test]
fn damage_waits_for_reference_tick_and_retains_target_after_movement() {
    let (mut w, id, hit) = launch_at_distance(3);
    assert_eq!(hit.at, 5);
    assert_eq!(w.npcs[0].hp, 100);
    // Keep damage deterministic while exercising the real cast and tick path.
    w.spell_hits[0].damage = 7;
    let xp_at_launch = w.players[USER].skills.xp;
    player(&mut w).position.x += 40;
    player(&mut w).combat_target = None;
    player(&mut w).spell = 255;
    w.npcs[0].position.y += 2;
    while w.tick_count < hit.at - 1 {
        w.step_tick();
        assert_eq!(w.npcs[0].hp, 100);
    }
    w.step_tick();
    assert_eq!(w.npcs[0].index, id);
    assert_eq!(w.npcs[0].hp, 93);
    assert_eq!(w.players[USER].skills.xp, xp_at_launch);
    assert!(w.spell_hits.is_empty());
    w.step_tick();
    assert_eq!(w.npcs[0].hp, 93);
}

#[test]
fn magic_experience_is_awarded_once_at_launch() {
    let (mut w, _, hit) = launch_at_distance(3);
    let spell = hit.spell;
    assert_eq!(
        w.players[USER].skills.xp[MAGIC],
        xp_for_level(99) + spell.xp.round() as u32 + hit.damage * 2
    );
    assert_eq!(
        w.players[USER].skills.xp[skill_id::HITPOINTS],
        xp_for_level(10) + (f64::from(hit.damage) * 4.0 / 3.0).round() as u32
    );
    let xp = w.players[USER].skills.xp;
    player(&mut w).combat_target = None;
    while w.tick_count <= hit.at {
        w.step_tick();
    }
    assert_eq!(w.players[USER].skills.xp, xp);
}

#[test]
fn launch_damage_and_experience_are_capped_to_current_target_hitpoints() {
    let (w, _, hit) = launch_with_hitpoints(3, 1);
    assert!(hit.damage <= 1);
    assert_eq!(w.npcs[0].hp, 1);
    assert_eq!(
        w.players[USER].skills.xp[MAGIC],
        xp_for_level(99) + hit.spell.xp.round() as u32 + hit.damage * 2
    );
}

#[test]
fn all_spell_tiers_use_euclidean_travel_time_and_blitz_adds_one_tick() {
    let from = Position {
        x: 3200,
        y: 3200,
        plane: 0,
    };
    for (dx, dy, ticks) in [
        (0, 0, 2),
        (1, 0, 3),
        (2, 0, 3),
        (2, 2, 4),
        (3, 4, 5),
        (8, 8, 8),
    ] {
        let target = Position {
            x: from.x + dx,
            y: from.y + dy,
            ..from
        };
        for name in [
            "Wind Strike",
            "Curse",
            "Bind",
            "Blood Barrage",
            "Ice Blitz",
            "Smoke Blitz",
        ] {
            let spell = SPELLS[lookup(name).unwrap()];
            assert_eq!(
                hit_delay(spell, from, target),
                ticks + u64::from(name.ends_with("Blitz"))
            );
        }
    }
}

#[test]
fn dead_and_respawned_npc_cannot_receive_a_previous_lifes_projectile() {
    let (mut w, _, hit) = launch_at_distance(8);
    player(&mut w).combat_target = None;
    w.spell_hits[0].damage = 7;
    w.npcs[0].hp = 1;
    w.npcs[0].poison_severity = 20;
    w.npcs[0].poison_ticks = 1;
    w.step_tick();
    assert!(!w.npcs[0].alive());
    w.npcs[0].respawn_at = Some(w.tick_count + 1);
    w.step_tick();
    assert!(w.npcs[0].alive());
    let hp = w.npcs[0].hp;
    while w.tick_count <= hit.at {
        w.step_tick();
    }
    assert_eq!(w.npcs[0].hp, hp);
    assert!(w.spell_hits.is_empty());
}

#[test]
fn removed_encounter_index_can_be_reused_without_receiving_old_spell_damage() {
    let (mut w, id, hit) = launch_at_distance(3);
    let replacement = w.npcs[0].clone();
    w.spell_hits[0].damage = 7;
    player(&mut w).encounter_index = Some(id);
    w.remove_encounter(USER);
    assert!(w.npcs.is_empty());
    w.npcs.push(replacement);
    while w.tick_count <= hit.at {
        w.step_tick();
    }
    assert_eq!(w.npcs[0].hp, 100);
}

#[test]
fn removed_witch_experiment_index_cannot_receive_an_old_projectile() {
    let (mut w, id, hit) = launch_at_distance(3);
    let replacement = w.npcs[0].clone();
    w.spell_hits[0].damage = 7;
    player(&mut w).witch_experiment = Some(id);
    w.witch_cleanup(USER);
    assert!(w.npcs.is_empty());
    assert_eq!(w.npc_generations[&id], 1);
    assert!(w.players[USER].witch_experiment.is_none());
    assert!(w.players[USER].combat_target.is_none());
    w.npcs.push(replacement);
    while w.tick_count <= hit.at {
        w.step_tick();
    }
    assert_eq!(w.npcs[0].hp, 100);
    assert!(w.spell_hits.is_empty());
}

#[test]
fn caster_death_logout_and_disconnect_cancel_launched_projectiles() {
    for reason in ["death", "logout", "disconnect"] {
        let (mut w, _, hit) = launch_at_distance(3);
        w.spell_hits[0].damage = 7;
        match reason {
            "death" => w.kill_player(USER),
            "logout" => {
                w.logout_player(USER).unwrap();
                w.login_player(USER, "pw").unwrap();
            }
            _ => w.detach_session(USER),
        }
        if let Some(p) = w.players.get_mut(USER) {
            p.combat_target = None;
        }
        assert!(w.spell_hits.is_empty());
        while w.tick_count <= hit.at {
            w.step_tick();
        }
        assert_eq!(w.npcs[0].hp, 100, "{reason}");
    }
}

#[test]
fn simultaneous_lethal_impacts_resolve_death_drops_and_kill_experience_once() {
    let (mut w, id, mut hit) = launch_at_distance(3);
    player(&mut w).combat_target = None;
    w.npcs[0].hp = 5;
    hit.damage = 5;
    w.spell_hits = vec![hit.clone(), hit.clone()];
    let xp = w.players[USER].skills.xp;
    let def = super::super::npc_def(w.npcs[0].npc_id);
    while w.tick_count < hit.at {
        w.step_tick();
    }
    assert!(!w.npcs[0].alive());
    assert_eq!(w.npcs[0].hp, 0);
    assert_eq!(w.npc_generations[&id], 1);
    assert_eq!(
        w.ground_items
            .iter()
            .filter(|item| item.item_id == super::super::ITEM_BONES)
            .count(),
        1
    );
    assert_eq!(
        w.players[USER].skills.xp[MAGIC],
        xp[MAGIC] + (def.xp * 4.0).round() as u32
    );
    assert!(w.spell_hits.is_empty());
}

#[test]
fn combat_audio_all_shipped_spells_match_original_pairs_and_blitz_delay() {
    let from = Position {
        x: 3200,
        y: 3200,
        plane: 0,
    };
    let target = Position {
        x: 3202,
        y: 3202,
        plane: 0,
    };
    for (name, cast_sound, impact_sound) in [
        ("Bind", 101, 99),
        ("Blood Barrage", 106, 102),
        ("Blood Blitz", 106, 104),
        ("Blood Burst", 106, 105),
        ("Blood Rush", 108, 110),
        ("Confuse", 119, 121),
        ("Curse", 127, 126),
        ("Earth Blast", 128, 129),
        ("Earth Bolt", 130, 131),
        ("Earth Strike", 132, 133),
        ("Earth Wave", 134, 135),
        ("Enfeeble", 148, 150),
        ("Entangle", 151, 153),
        ("Fire Blast", 155, 156),
        ("Fire Bolt", 157, 158),
        ("Fire Strike", 160, 161),
        ("Fire Wave", 162, 163),
        ("Ice Barrage", 171, 168),
        ("Ice Blitz", 171, 169),
        ("Ice Burst", 171, 170),
        ("Ice Rush", 171, 173),
        ("Shadow Barrage", 178, 175),
        ("Shadow Blitz", 178, 176),
        ("Shadow Burst", 178, 177),
        ("Shadow Rush", 178, 179),
        ("Smoke Barrage", 183, 180),
        ("Smoke Blitz", 183, 181),
        ("Smoke Burst", 183, 182),
        ("Smoke Rush", 183, 185),
        ("Snare", 3003, 3002),
        ("Stun", 3004, 3005),
        ("Vulnerability", 3009, 3008),
        ("Water Blast", 207, 208),
        ("Water Bolt", 209, 210),
        ("Water Strike", 211, 212),
        ("Water Wave", 213, 214),
        ("Weaken", 3011, 3010),
        ("Wind Blast", 216, 217),
        ("Wind Bolt", 218, 219),
        ("Wind Strike", 220, 221),
        ("Wind Wave", 222, 223),
    ] {
        let spell = SPELLS[lookup(name).unwrap()];
        let action = combat_audio(spell, from, target, true).unwrap();
        assert_eq!(
            (action.sequence, action.cast_sound, action.impact_sound),
            (spell.sequence, cast_sound, impact_sound),
            "{name}"
        );
        let expected_delay = 110 + if name.ends_with("Blitz") { 30 } else { 0 };
        assert_eq!(
            (action.cast_delay, action.impact_delay, action.repeats),
            (20, expected_delay, 1),
            "{name}"
        );
        let splash = combat_audio(spell, from, target, false).unwrap();
        assert_eq!(
            (splash.cast_sound, splash.impact_sound, splash.impact_delay),
            (cast_sound, 227, expected_delay),
            "{name}"
        );
    }
    for &spell in SPELLS {
        assert_eq!(
            combat_audio(spell, from, target, true).is_some(),
            matches!(spell.effect, Effect::Attack(_, _)),
            "{}",
            spell.name
        );
    }
}

#[test]
fn combat_audio_curses_bind_and_ancients_use_positional_world_events() {
    for (name, book, cast_sound, impact_sound) in [
        ("Confuse", STANDARD, 119, 121),
        ("Bind", STANDARD, 101, 99),
        ("Ice Blitz", ANCIENT, 171, 169),
        ("Shadow Barrage", ANCIENT, 178, 175),
    ] {
        let mut w = world(99);
        let spell = SPELLS[lookup(name).unwrap()];
        let npc = w.npcs.iter_mut().find(|npc| npc.npc_id == 1).unwrap();
        npc.hp = 100;
        npc.wander_cooldown = 200;
        let (id, pos) = (npc.index, npc.position);
        player(&mut w).position = Position {
            x: pos.x + 2,
            y: pos.y + 2,
            ..pos
        };
        let caster = player(&mut w).position;
        player(&mut w).spellbook = book;
        pack(&mut w, spell.runes);
        let (tx, mut rx) = mpsc::unbounded_channel();
        w.attach_session(USER, tx);
        let _ = std::iter::from_fn(|| rx.try_recv().ok()).count();
        cast(&mut w, name);
        assert!(w.attack_npc(USER, id), "{name}");
        w.step_tick();
        assert_eq!(
            positional_frames(&mut rx),
            [positional_effect(cast_sound, caster)],
            "{name}"
        );
        let pending = w.spell_hits.last().unwrap().clone();
        let landed = pending.damage > 0 || matches!(spell.effect, Effect::Attack(0, _));
        assert_eq!(pending.at, if name.ends_with("Blitz") { 6 } else { 5 });
        if matches!(spell.effect, Effect::Attack(0, _)) {
            assert_eq!(pending.damage, 0);
            assert!(w.hexes.get_mut(&id).unwrap().active(w.tick_count));
        }
        player(&mut w).combat_target = None;
        while w.tick_count < pending.at - 1 {
            w.step_tick();
        }
        assert_eq!(
            positional_frames(&mut rx),
            [positional_effect(
                if landed { impact_sound } else { 227 },
                pos
            )],
            "{name}"
        );
        assert_eq!(w.npcs.iter().find(|npc| npc.index == id).unwrap().hp, 100);
    }
}

fn audio_listener(
    w: &mut WorldState,
    name: &str,
    position: Position,
) -> mpsc::UnboundedReceiver<Vec<u8>> {
    if name != USER {
        w.login_player(name, "pw").unwrap();
    }
    w.players.get_mut(name).unwrap().position = position;
    let (tx, mut rx) = mpsc::unbounded_channel();
    w.attach_session(name, tx);
    let _ = std::iter::from_fn(|| rx.try_recv().ok()).count();
    rx
}

#[test]
fn positional_spell_broadcast_selects_nearby_sessions_again_at_moving_target_impact() {
    let mut w = world(99);
    let npc = w.npcs.iter_mut().find(|npc| npc.npc_id == 1).unwrap();
    npc.hp = 100;
    npc.wander_cooldown = 200;
    let (id, origin) = (npc.index, npc.position);
    w.npcs.retain(|npc| npc.index == id);
    let caster = Position {
        x: origin.x + 3,
        ..origin
    };
    let mut own = audio_listener(&mut w, USER, caster);
    let mut near = audio_listener(
        &mut w,
        "near",
        Position {
            x: caster.x + 8,
            ..caster
        },
    );
    let mut far = audio_listener(
        &mut w,
        "far",
        Position {
            x: caster.x + 9,
            ..caster
        },
    );
    let mut plane = audio_listener(&mut w, "plane", Position { plane: 1, ..caster });
    let mut rt4 = audio_listener(&mut w, "legacy", caster);
    w.rt4_sessions.insert("legacy".into());
    pack(&mut w, &[(556, 1), (558, 1)]);
    cast(&mut w, "Wind Strike");
    assert!(w.attack_npc(USER, id));
    w.step_tick();
    assert_eq!(
        positional_frames(&mut own),
        [positional_effect(220, caster)]
    );
    assert_eq!(
        positional_frames(&mut near),
        [positional_effect(220, caster)]
    );
    assert!(positional_frames(&mut far).is_empty());
    assert!(positional_frames(&mut plane).is_empty());
    assert_eq!(
        positional_frames(&mut rt4),
        [positional_effect(220, caster)]
    );
    let hit = w.spell_hits.last().unwrap().clone();
    player(&mut w).combat_target = None;
    // Both listener selection and source coordinates must be fresh at impact.
    let moved = Position {
        x: origin.x + 30,
        y: origin.y + 1,
        ..origin
    };
    w.npcs[0].position = moved;
    w.players.get_mut("near").unwrap().position = Position {
        x: moved.x + 1,
        ..moved
    };
    w.players.get_mut("far").unwrap().position = moved;
    w.players.get_mut("plane").unwrap().position = Position { plane: 1, ..moved };
    while w.tick_count < hit.at - 1 {
        w.step_tick();
    }
    let impact = positional_effect(if hit.damage > 0 { 221 } else { 227 }, moved);
    assert!(positional_frames(&mut own).is_empty());
    assert_eq!(positional_frames(&mut near), [impact]);
    assert_eq!(positional_frames(&mut far), [impact]);
    assert!(positional_frames(&mut plane).is_empty());
    assert!(positional_frames(&mut rt4).is_empty());
    for _ in 0..3 {
        w.step_tick();
    }
    assert!(positional_frames(&mut own).is_empty());
    let hurt = vec![packets::PositionalEffect {
        delay: 0,
        ..positional_effect(513, moved)
    }];
    assert_eq!(positional_frames(&mut near), hurt);
    assert_eq!(positional_frames(&mut far), hurt);
}

#[test]
fn positional_spell_impact_rejects_invalidated_target_and_caster() {
    for reason in [
        "dead",
        "despawn",
        "generation",
        "caster_dead",
        "logout",
        "disconnect",
    ] {
        let (mut w, _, hit) = launch_at_distance(3);
        player(&mut w).combat_target = None;
        let source = w.npcs[0].position;
        let mut listener = audio_listener(&mut w, "listener", source);
        match reason {
            "dead" => w.npcs[0].hp = 0,
            "despawn" => w.npcs.clear(),
            "generation" => *w.npc_generations.entry(hit.target).or_default() += 1,
            "caster_dead" => w.kill_player(USER),
            "logout" => {
                w.logout_player(USER).unwrap();
            }
            _ => w.detach_session(USER),
        }
        while w.tick_count <= hit.at {
            w.step_tick();
        }
        assert!(positional_frames(&mut listener).is_empty(), "{reason}");
    }
}
