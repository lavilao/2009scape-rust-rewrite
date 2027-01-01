use super::*;
use rs2009_db::Db;

fn fixture() -> (WorldState, u16, mpsc::UnboundedReceiver<Vec<u8>>) {
    let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
    w.terrain = None;
    w.login_player("listener", "pw").unwrap();
    let n = w.npcs.iter_mut().find(|n| n.npc_id == 1).unwrap();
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
    let (w, id, mut rx) = fixture();
    let npc = w.npcs.iter().find(|n| n.index == id).unwrap();
    let mut events = Vec::new();
    attack(&mut events, npc, 7);
    impact(&mut events, npc, 7, ImpactOutcome::Damage(0), true);
    impact(&mut events, npc, 7, ImpactOutcome::Damage(1), true);
    death(&mut events, npc, 7);
    w.emit_npc_events(&mut events);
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
    w.emit_npc_events(&mut e);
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
            w.tick_combat();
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
        let hits = hit_frames(&mut rx);
        assert_eq!(hits.len(), usize::from(expected), "{name}");
        if expected {
            assert_eq!(hits[0].primary, (3, 1));
        }
        let n = w.npcs.iter_mut().find(|n| n.index == id).unwrap();
        n.poison_severity = 20;
        n.poison_ticks = 1;
        w.tick_npcs();
        let hits = hit_frames(&mut rx);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].primary, (4, 2));
    }
}
