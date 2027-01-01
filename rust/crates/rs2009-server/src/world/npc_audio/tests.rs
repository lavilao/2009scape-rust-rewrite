use super::*;
use rs2009_db::Db;

fn fixture() -> (WorldState, u16, mpsc::UnboundedReceiver<Vec<u8>>) {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.terrain = None;
    w.login_player("listener", "pw").unwrap();
    let index = w.npcs.iter().find(|n| n.npc_id == 1).unwrap().index;
    w.npcs.retain(|n| n.index == index);
    let n = &mut w.npcs[0];
    n.hp = 100;
    n.wander_cooldown = 200;
    let (id, pos) = (n.index, n.position);
    w.players.get_mut("listener").unwrap().position = pos;
    let (tx, mut rx) = mpsc::unbounded_channel();
    w.attach_session("listener", tx);
    while rx.try_recv().is_ok() {}
    (w, id, rx)
}
fn frames(rx: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|f| matches!(f[0], 131 | 133))
        .collect()
}
fn sounds(rows: &[Vec<u8>]) -> Vec<u16> {
    rows.iter()
        .filter(|r| r[0] == 131)
        .filter_map(|r| packets::PositionalEffect::decode(&r[1..]).map(|e| e.sound))
        .collect()
}

#[test]
fn accepted_attack_zero_hit_defence_and_lethal_hurt_then_death() {
    let (mut w, id, mut rx) = fixture();
    let npc = w.npcs.iter().find(|n| n.index == id).unwrap();
    let mut events = Vec::new();
    attack(&mut events, npc, 7);
    impact(&mut events, npc, 7, ImpactOutcome::Damage(0), true);
    impact(&mut events, npc, 7, ImpactOutcome::Damage(1), true);
    death(&mut events, npc, 7);
    w.emit_npc_events(&mut events);
    w.npcs[0].hp = 0;
    w.npcs[0].respawn_at = Some(16);
    w.npc_generations.insert(id, 8);
    w.prepare_npc_impacts();
    let f = frames(&mut rx);
    assert_eq!(sounds(&f), [511, 513, 512]);
    let seq: Vec<_> = f
        .iter()
        .filter(|f| f[0] == 133)
        .map(|f| packets::NpcSequence::decode(&f[1..]).unwrap())
        .collect();
    assert_eq!(
        seq.iter().map(|s| s.sequence).collect::<Vec<_>>(),
        [422, 404, 404, 9055]
    );
    assert!(seq.iter().all(|s| s.generation == 7 && s.index == id));
    assert!(seq.last().unwrap().death);
    for f in f.iter().filter(|f| f[0] == 131) {
        let e = packets::PositionalEffect::decode(&f[1..]).unwrap();
        assert_eq!((e.radius, e.repeats, e.delay), (8, 1, 0));
    }
}

#[test]
fn authoritative_retaliation_emits_only_at_accepted_swing() {
    let (mut w, id, mut rx) = fixture();
    w.tick_combat();
    assert!(frames(&mut rx).is_empty());
    w.npcs.iter_mut().find(|n| n.index == id).unwrap().target = Some("listener".into());
    w.tick_combat();
    assert_eq!(sounds(&frames(&mut rx)), [511]);
    w.tick_combat();
    assert!(frames(&mut rx).is_empty(), "cooldown is silent");
}

#[test]
fn poison_death_without_owner_emits_once_before_remove_without_hurt() {
    let (mut w, id, mut rx) = fixture();
    let n = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
    n.hp = 1;
    n.poison_severity = 20;
    n.poison_ticks = 1;
    n.poison_owner = None;
    w.npc_generations.insert(id, 9);
    w.tick_npcs();
    w.prepare_npc_impacts();
    let all: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(sounds(&all), [512]);
    let death = all.iter().position(|f| f[0] == 133).unwrap();
    let remove = all
        .iter()
        .position(|f| f == &packets::encode_npc_remove(id))
        .unwrap();
    assert!(death < remove);
    let seq = packets::NpcSequence::decode(&all[death][1..]).unwrap();
    assert!(seq.death);
    assert_eq!(seq.generation, 9);
    assert_eq!(w.npc_generations[&id], 10);
    w.tick_npcs();
    assert!(frames(&mut rx).is_empty());
}

#[test]
fn due_simultaneous_projectiles_emit_one_lethal_pair_with_old_generation() {
    let (mut w, id, mut rx) = fixture();
    w.tick_count = 10;
    w.npcs.iter_mut().find(|n| n.index == id).unwrap().hp = 3;
    let spell = rs2009_protocol::magic::SPELLS
        .iter()
        .copied()
        .find(|s| s.name == "Wind Strike")
        .unwrap();
    let hit = magic::PendingHit {
        caster: "listener".into(),
        caster_uid: w.players["listener"].uid,
        target: id,
        generation: 0,
        spell,
        damage: 3,
        at: w.tick_count,
    };
    w.spell_hits = vec![hit.clone(), hit];
    w.tick_combat();
    w.prepare_npc_impacts();
    let all: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(sounds(&all), [513, 512]);
    let actions: Vec<_> = all
        .iter()
        .filter(|f| f[0] == 133)
        .map(|f| packets::NpcSequence::decode(&f[1..]).unwrap())
        .collect();
    assert_eq!(actions.len(), 1, "magic has no generic defence sequence");
    assert!(actions[0].death);
    assert_eq!(actions[0].generation, 0);
    assert_eq!(w.npc_generations[&id], 1);
}

#[test]
fn original_silence_reset_and_sequence_only_bork() {
    let (mut w, id, mut rx) = fixture();
    let n = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
    n.npc_id = 655;
    let mut e = Vec::new();
    impact(&mut e, n, 0, ImpactOutcome::Damage(8), true);
    w.emit_npc_events(&mut e);
    let f = frames(&mut rx);
    assert_eq!(f.len(), 1);
    assert_eq!(
        packets::NpcSequence::decode(&f[0][1..]).unwrap().sequence,
        65535
    );
    let n = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
    n.npc_id = 7133;
    attack(&mut e, n, 0);
    death(&mut e, n, 0);
    n.hp = 0;
    n.respawn_at = Some(16);
    w.npc_generations.insert(id, 1);
    w.emit_npc_events(&mut e);
    w.prepare_npc_impacts();
    let f = frames(&mut rx);
    assert!(sounds(&f).is_empty());
    assert_eq!(
        f.iter()
            .map(|f| packets::NpcSequence::decode(&f[1..]).unwrap().sequence)
            .collect::<Vec<_>>(),
        [8754, 8756]
    );
}

#[test]
fn positional_recipients_include_rt4_but_exclude_far_and_other_plane() {
    let (mut w, id, mut rx) = fixture();
    let pos = w.players["listener"].position;
    w.rt4_sessions.insert("listener".into());
    let mut e = Vec::new();
    attack(&mut e, w.npcs.iter().find(|n| n.index == id).unwrap(), 0);
    w.emit_npc_events(&mut e);
    let f = frames(&mut rx);
    assert_eq!(sounds(&f), [511]);
    assert_eq!(
        f.len(),
        2,
        "RT4 receives the authoritative action and sound"
    );
    let action = f
        .iter()
        .find_map(|f| (f[0] == 133).then(|| packets::NpcSequence::decode(&f[1..]).unwrap()))
        .unwrap();
    assert_eq!(
        (action.index, action.generation, action.sequence),
        (id, 0, 422)
    );
    for p in [
        Position {
            x: pos.x + 9,
            ..pos
        },
        Position {
            plane: (pos.plane + 1) % 4,
            ..pos
        },
    ] {
        w.players.get_mut("listener").unwrap().position = p;
        sound(&mut e, 1, pos, 0);
        w.emit_npc_events(&mut e);
        assert!(frames(&mut rx).is_empty());
    }
}

#[test]
fn zero_spell_outcomes_keep_signed_splash_and_effect_hurt_without_hp_damage() {
    for (name, effect_id, expected) in [
        ("Wind Strike", 227, ImpactOutcome::SpellSplash),
        ("Bind", 99, ImpactOutcome::SpellEffect),
        ("Curse", 126, ImpactOutcome::SpellEffect),
    ] {
        let (mut w, id, mut rx) = fixture();
        let spell = rs2009_protocol::magic::SPELLS
            .iter()
            .copied()
            .find(|s| s.name == name)
            .unwrap();
        assert_eq!(outcome(0, Some(spell)), expected);
        // Keep the listener audible but outside melee retaliation range.
        w.players.get_mut("listener").unwrap().position.x += 3;
        w.tick_count = 9;
        w.spell_hits.push(magic::PendingHit {
            caster: "listener".into(),
            caster_uid: w.players["listener"].uid,
            target: id,
            generation: 0,
            spell,
            damage: 0,
            at: 10,
        });
        w.tick_combat();
        let emitted = frames(&mut rx);
        assert_eq!(sounds(&emitted), [effect_id], "{name}: visual impact");
        assert_eq!(
            packets::PositionalEffect::decode(&emitted[0][1..])
                .unwrap()
                .delay,
            20
        );
        w.tick_count = 10;
        w.tick_combat();
        let emitted = frames(&mut rx);
        assert_eq!(
            sounds(&emitted),
            [513],
            "{name}: signed nonzero impact outcome"
        );
        assert_eq!(
            packets::PositionalEffect::decode(&emitted[0][1..])
                .unwrap()
                .delay,
            0
        );
        assert!(
            emitted.iter().all(|f| f[0] != 133),
            "no generic magic defence"
        );
        let npc = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
        assert_eq!(npc.hp, 100);
        npc.poison_severity = 20;
        npc.poison_ticks = 1;
        w.tick_npcs();
        assert!(
            frames(&mut rx).is_empty(),
            "nonlethal poison is not a combat impact"
        );
    }
    assert_eq!(outcome(0, None), ImpactOutcome::Damage(0));
}

fn hit_frames(rx: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<packets::NpcHit> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|f| {
            (f[0] == packets::OPCODE_NPC_HIT)
                .then(|| packets::NpcHit::decode(&f[1..]))
                .flatten()
        })
        .collect()
}
#[test]
fn actual_melee_and_ranged_strikes_emit_authoritative_misses_and_health() {
    for ranged in [false, true] {
        let (mut w, id, mut rx) = fixture();
        if ranged {
            let p = w.players.get_mut("listener").unwrap();
            p.equipment
                .push(rs2009_db::saves::ItemStack { id: 841, amount: 1 });
            p.inventory.push(rs2009_db::saves::ItemStack {
                id: 882,
                amount: 200,
            });
        }
        let mut miss = false;
        let mut damage = false;
        for _ in 0..100 {
            w.players.get_mut("listener").unwrap().current_hp = 100;
            w.players.get_mut("listener").unwrap().combat_cooldown = 0;
            w.players.get_mut("listener").unwrap().combat_target = Some(id);
            w.npcs.iter_mut().find(|n| n.index == id).unwrap().hp = 100;
            w.tick_count += 1;
            w.tick_combat();
            w.prepare_npc_impacts();
            let hits = hit_frames(&mut rx);
            assert_eq!(hits.len(), 1, "one accepted strike, ranged={ranged}");
            let hit = hits[0];
            assert_eq!(hit.generation, 0);
            let n = w.npcs.iter().find(|n| n.index == id).unwrap();
            assert_eq!(hit.primary.0 as i16, 100 - n.hp);
            assert_eq!(
                hit.health,
                if n.hp >= n.max_hp() {
                    255
                } else {
                    (i32::from(n.hp) * 255 / i32::from(n.max_hp())) as u8
                }
            );
            miss |= hit.primary == (0, 0);
            damage |= hit.primary.1 == 1;
            if miss && damage {
                break;
            }
        }
        assert!(miss && damage);
    }
}
#[test]
fn actual_delayed_magic_and_poison_have_distinct_hit_rules() {
    for (name, damage, expected) in [
        ("Wind Strike", 0, false),
        ("Bind", 0, false),
        ("Curse", 0, false),
        ("Wind Strike", 3, true),
    ] {
        let (mut w, id, mut rx) = fixture();
        let spell = rs2009_protocol::magic::SPELLS
            .iter()
            .copied()
            .find(|s| s.name == name)
            .unwrap();
        w.spell_hits.push(magic::PendingHit {
            caster: "listener".into(),
            caster_uid: w.players["listener"].uid,
            target: id,
            generation: 0,
            spell,
            damage,
            at: 0,
        });
        w.tick_combat();
        w.prepare_npc_impacts();
        let hits = hit_frames(&mut rx);
        assert_eq!(hits.len(), usize::from(expected), "{name}");
        if expected {
            assert_eq!(hits[0].primary, (3, 1));
        }
        let n = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
        n.poison_severity = 20;
        n.poison_ticks = 1;
        w.tick_count += 1;
        w.tick_npcs();
        w.prepare_npc_impacts();
        let hits = hit_frames(&mut rx);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].primary, (4, 2));
    }
}

fn projectile(w: &mut WorldState, id: u16, damage: u32) {
    w.spell_hits.push(magic::PendingHit {
        caster: "listener".into(),
        caster_uid: w.players["listener"].uid,
        target: id,
        generation: w.npc_generation(id),
        spell: rs2009_protocol::magic::SPELLS
            .iter()
            .copied()
            .find(|s| s.name == "Wind Strike")
            .unwrap(),
        damage,
        at: w.tick_count + 1,
    });
}

fn decode_hits(rows: &[Vec<u8>]) -> Vec<packets::NpcHit> {
    rows.iter()
        .filter(|f| f[0] == packets::OPCODE_NPC_HIT)
        .map(|f| packets::NpcHit::decode(&f[1..]).unwrap())
        .collect()
}

#[test]
fn world_tick_combines_poison_and_combat_then_flushes_fifo_on_idle_ticks() {
    let (mut w, id, mut rx) = fixture();
    w.npcs[0].hp = 10;
    w.npcs[0].poison_severity = 20;
    w.npcs[0].poison_ticks = 1;
    w.players.get_mut("listener").unwrap().position.x += 3;
    for damage in [1, 1, 1, 1] {
        projectile(&mut w, id, damage);
    }
    w.step_tick();
    let rows: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let first = decode_hits(&rows);
    assert_eq!(first.len(), 1, "all producers share one render boundary");
    assert_eq!(
        (first[0].primary, first[0].secondary),
        ((4, 2), Some((1, 1)))
    );
    assert_eq!(w.npcs[0].hp, 2);
    assert_eq!(
        first[0].health,
        (2 * 255 / w.npcs[0].max_hp()) as u8,
        "health includes impacts still queued for later ticks"
    );
    assert_eq!(
        sounds(&rows).iter().filter(|&&s| s == 513).count(),
        4,
        "only spell outcomes produce hurt audio; poison does not"
    );
    assert!(
        rows.iter().all(|f| f[0] != 133),
        "no poison defence animation"
    );
    w.prepare_npc_impacts();
    assert!(
        hit_frames(&mut rx).is_empty(),
        "cannot drain twice in one tick"
    );
    // Healing is sampled at preparation, without generating a new impact.
    w.npcs[0].hp = 3;
    w.npcs[0].target = None;
    w.step_tick();
    let second = hit_frames(&mut rx);
    assert_eq!(second.len(), 1);
    assert_eq!(
        (second[0].primary, second[0].secondary),
        ((1, 1), Some((1, 1)))
    );
    assert_eq!(second[0].health, (3 * 255 / w.npcs[0].max_hp()) as u8);
    w.step_tick();
    let third = hit_frames(&mut rx);
    assert_eq!(third.len(), 1);
    assert_eq!((third[0].primary, third[0].secondary), ((1, 1), None));
    assert!(first[0].serial < second[0].serial && second[0].serial < third[0].serial);
    w.npcs[0].hp = 5;
    w.stream_npcs();
    w.step_tick();
    assert!(
        hit_frames(&mut rx).is_empty(),
        "HP snapshots never produce impacts"
    );
    assert!(w.npc_impacts.pending.is_empty());
}

#[test]
fn lethal_backlog_retains_life_until_final_hit_then_death_remove_and_respawn() {
    let (mut w, id, mut rx) = fixture();
    w.npc_seen.entry("listener".into()).or_default().insert(id);
    w.npcs[0].hp = 7;
    w.npcs[0].poison_severity = 20;
    w.npcs[0].poison_ticks = 1;
    for _ in 0..3 {
        projectile(&mut w, id, 1);
    }
    w.step_tick();
    assert!(!w.npcs[0].alive());
    assert_eq!(
        w.npc_generation(id),
        1,
        "projectiles invalidate at death immediately"
    );
    let rows: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let first = decode_hits(&rows);
    assert_eq!(first.len(), 1);
    assert_eq!(
        (first[0].primary, first[0].secondary, first[0].health),
        ((4, 2), Some((1, 1)), 0)
    );
    assert!(!rows.iter().any(|f| f == &packets::encode_npc_remove(id)));
    assert!(!rows
        .iter()
        .filter(|f| f[0] == 133)
        .any(|f| packets::NpcSequence::decode(&f[1..]).unwrap().death));
    assert!(w.npc_impacts_pending(id, 1, 0));
    w.stream_npcs();
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|f| f == packets::encode_npc_remove(id)),
        "stream retains the observed corpse"
    );
    // Even an overdue respawn must not replace a life with real impacts queued.
    w.npcs[0].respawn_at = Some(w.tick_count + 1);
    projectile(&mut w, id, 9); // dead life cannot accept another impact
    w.step_tick();
    assert!(!w.npcs[0].alive());
    let rows: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let second = decode_hits(&rows);
    assert_eq!(second.len(), 1);
    assert_eq!(
        (second[0].primary, second[0].secondary, second[0].generation),
        ((1, 1), Some((1, 1)), 0)
    );
    let hit = rows.iter().position(|f| f[0] == 138).unwrap();
    let death = rows
        .iter()
        .position(|f| f[0] == 133 && packets::NpcSequence::decode(&f[1..]).unwrap().death)
        .unwrap();
    let remove = rows
        .iter()
        .position(|f| f == &packets::encode_npc_remove(id))
        .unwrap();
    assert!(hit < death && death < remove);
    assert!(
        sounds(&rows).is_empty(),
        "idle flush never repeats combat audio"
    );
    assert!(w.npc_impacts.pending.is_empty());
    w.step_tick();
    assert!(w.npcs[0].alive());
    assert_eq!(w.npc_generation(id), 2);
    assert!(hit_frames(&mut rx).is_empty());
}

#[test]
fn queued_impacts_cancel_on_departure_morph_generation_change_or_reuse() {
    for change in ["departure", "morph", "generation", "respawn", "dead-reuse"] {
        let (mut w, id, mut rx) = fixture();
        w.npcs[0].hp = 100;
        for _ in 0..5 {
            projectile(&mut w, id, 1);
        }
        w.step_tick();
        assert_eq!(hit_frames(&mut rx).len(), 1);
        match change {
            "departure" => w.npcs.clear(),
            "morph" => w.npcs[0].npc_id = 2,
            "generation" => {
                w.npc_generations.insert(id, 1);
            }
            "respawn" => {
                w.npcs[0].respawn_at = Some(w.tick_count + 1);
                w.npc_generations.insert(id, 1);
            }
            "dead-reuse" => {
                let mut e = Vec::new();
                death(&mut e, &w.npcs[0], 0);
                w.emit_npc_events(&mut e);
                w.npc_generations.insert(id, 2);
            }
            _ => unreachable!(),
        }
        w.step_tick();
        assert!(hit_frames(&mut rx).is_empty(), "{change}");
        assert!(w.npc_impacts.pending.is_empty(), "{change}");
    }
}

/// Actual quest ownership/state and damage producers, with deterministic due
/// projectile rolls. No impact/death events are fabricated by these fixtures.
fn quest_actor(npc_id: u16) -> (WorldState, u16, mpsc::UnboundedReceiver<Vec<u8>>) {
    let (mut w, _, rx) = fixture();
    let index = u16::MAX - 1;
    let pos = match npc_id {
        1053 => Position {
            x: 3447,
            y: 3402,
            plane: 0,
        },
        897 => Position {
            x: 2936,
            y: 3463,
            plane: 0,
        },
        655 => Position {
            x: 2862,
            y: 9734,
            plane: 0,
        },
        2285 => Position {
            x: 2460,
            y: 4963,
            plane: 0,
        },
        _ => unreachable!(),
    };
    let n = &mut w.npcs[0];
    n.index = index;
    n.npc_id = npc_id;
    n.spawn = pos;
    n.position = pos;
    n.hp = 4;
    n.target = Some("listener".into());
    let p = w.players.get_mut("listener").unwrap();
    p.position = Position {
        x: pos.x - 1,
        ..pos
    };
    p.current_hp = 99;
    match npc_id {
        1053 => {
            p.quests.insert(40, 75);
            p.nature_spirit_ghast = Some((index, 0));
        }
        897 => {
            p.quests.insert(24, 10);
            p.witch_house.shed = true;
            p.witch_experiment = Some(index);
        }
        655 => {
            p.quests.insert(28, 20);
            p.lost_spirit = Some(index);
        }
        2285 => {
            p.quests.insert(22, 2);
            p.appearance.gender = 1;
            p.recruitment.active = true;
            p.recruitment.order = [2, 0, 1, 3, 4];
            p.recruitment.leye = Some(index);
            p.recruitment.until = 400;
        }
        _ => unreachable!(),
    }
    // Force Witch's next form to reuse this exact index once cleanup is safe.
    // The other actor reserves the only higher available index.
    let mut reserve = w.npcs[0].clone();
    reserve.index = u16::MAX;
    reserve.npc_id = 1;
    reserve.target = None;
    w.npcs.push(reserve);
    w.npc_seen
        .entry("listener".into())
        .or_default()
        .insert(index);
    (w, index, rx)
}

fn collect(rx: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn terminal_pair(rows: &[Vec<u8>], id: u16, npc_id: u16, impacts: usize) -> packets::NpcHit {
    let hits = decode_hits(rows);
    assert_eq!(hits.len(), 1);
    let hit = hits[0];
    assert_eq!(
        (hit.index, hit.npc_id, hit.generation, hit.health),
        (id, npc_id, 0, 0)
    );
    assert_eq!(hit.primary, (1, 1));
    assert_eq!(hit.secondary, (impacts == 2).then_some((1, 1)));
    let hit_at = rows.iter().position(|f| f[0] == 138).unwrap();
    let death_at = rows
        .iter()
        .position(|f| {
            f[0] == 133
                && packets::NpcSequence::decode(&f[1..])
                    .is_some_and(|s| s.index == id && s.generation == 0 && s.death)
        })
        .unwrap();
    let remove_at = rows
        .iter()
        .position(|f| f == &packets::encode_npc_remove(id))
        .unwrap();
    assert!(hit_at < death_at && death_at < remove_at);
    hit
}

#[test]
fn quest_death_cleanup_preserves_single_terminal_hits_in_real_world_step() {
    for npc_id in [1053, 897, 655, 2285] {
        let (mut w, id, mut rx) = quest_actor(npc_id);
        w.npcs[0].hp = 1;
        projectile(&mut w, id, 1);
        w.step_tick();
        let rows = collect(&mut rx);
        terminal_pair(&rows, id, npc_id, 1);
        assert!(w
            .npcs
            .iter()
            .any(|n| n.index == id && n.npc_id == npc_id && !n.alive()));
        assert!(!w.npc_death_impacts_pending(id));
        w.step_tick();
        assert!(!w.npcs.iter().any(|n| n.index == id && n.npc_id == npc_id));
        match npc_id {
            1053 => assert_eq!(w.players["listener"].nature_spirit.ghasts_killed, 1),
            897 => assert_eq!(w.players["listener"].witch_house.form, 1),
            655 => assert_eq!(w.players["listener"].quests.get(&28), Some(&21)),
            2285 => assert!(w.players["listener"].recruitment.passed),
            _ => unreachable!(),
        }
    }
}

#[test]
fn quest_death_backlogs_finish_before_cleanup_transformation_and_index_reuse() {
    for npc_id in [1053, 897, 655, 2285] {
        let (mut w, id, mut rx) = quest_actor(npc_id);
        for _ in 0..4 {
            projectile(&mut w, id, 1);
        }
        w.step_tick();
        let first = collect(&mut rx);
        let hits = decode_hits(&first);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].primary, hits[0].secondary, hits[0].health),
            ((1, 1), Some((1, 1)), 0)
        );
        assert!(w.npc_impacts_pending(id, npc_id, 0));
        assert!(!first.iter().any(|f| f == &packets::encode_npc_remove(id)));
        assert!(!first
            .iter()
            .filter(|f| f[0] == 133)
            .any(
                |f| packets::NpcSequence::decode(&f[1..]).is_some_and(|s| s.index == id && s.death)
            ));
        if npc_id == 897 {
            assert_eq!(w.players["listener"].witch_house.form, 0);
        }
        if npc_id == 2285 {
            assert!(!w.players["listener"].recruitment.passed);
        }
        w.step_tick();
        let second = collect(&mut rx);
        let last = terminal_pair(&second, id, npc_id, 2);
        assert!(last.serial > hits[0].serial);
        assert!(w
            .npcs
            .iter()
            .any(|n| n.index == id && n.npc_id == npc_id && !n.alive()));
        w.step_tick();
        let cleanup = collect(&mut rx);
        assert!(decode_hits(&cleanup).is_empty());
        assert!(!w.npcs.iter().any(|n| n.index == id && n.npc_id == npc_id));
        if npc_id == 897 {
            assert_eq!(w.players["listener"].witch_experiment, Some(id));
            assert_eq!(w.players["listener"].witch_house.form, 1);
            let next = w.npcs.iter().find(|n| n.index == id).unwrap();
            assert_eq!(next.npc_id, 898);
            assert!(next.alive());
            assert_eq!(next.hp, next.max_hp());
            assert_eq!(w.npc_generation(id), 2);
        } else {
            // A subsequent encounter may reuse an index only after the old
            // terminal frames have been delivered. It inherits no queue.
            let mut replacement = w.npcs[0].clone();
            replacement.index = id;
            replacement.npc_id = 1;
            replacement.respawn_at = None;
            replacement.hp = 100;
            replacement.target = None;
            w.npcs.push(replacement);
        }
        w.players.get_mut("listener").unwrap().combat_target = None;
        w.step_tick();
        assert!(
            decode_hits(&collect(&mut rx)).is_empty(),
            "no stale hits on reuse for {npc_id}"
        );
        assert!(w.npc_impacts.pending.is_empty());
    }
}

#[test]
fn quest_departure_cancels_even_lethal_backlogs_without_transforming_or_passing() {
    for npc_id in [1053, 897, 655, 2285] {
        let (mut w, id, mut rx) = quest_actor(npc_id);
        if npc_id == 1053 {
            // Ghast success releases its owner token immediately. Exercise its
            // real departure path while that owned incarnation is still alive.
            w.npcs[0].hp = 100;
        }
        for _ in 0..4 {
            projectile(&mut w, id, 1);
        }
        w.step_tick();
        collect(&mut rx);
        // The same actual-departure cleanup used by logout/teleport must win
        // over successful-death retention, even between prepared FIFO pairs.
        match npc_id {
            1053 => w.nature_spirit_cleanup("listener"),
            897 => w.witch_cleanup("listener"),
            655 => w.lost_cleanup("listener"),
            2285 => w.recruitment_leave("listener"),
            _ => unreachable!(),
        }
        w.step_tick();
        let rows = collect(&mut rx);
        assert!(decode_hits(&rows).is_empty());
        assert!(!rows
            .iter()
            .filter(|f| f[0] == 133)
            .any(
                |f| packets::NpcSequence::decode(&f[1..]).is_some_and(|s| s.index == id && s.death)
            ));
        assert!(w.npc_impacts.pending.is_empty());
        assert_eq!(w.players["listener"].witch_house.form, 0);
        assert!(!w.players["listener"].recruitment.passed);
    }
}
