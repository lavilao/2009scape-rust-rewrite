use super::*;
use rs2009_protocol::{model::FrameSound, packets::ObjectView, PacketWriter};

#[test]
fn delayed_action_masks_keep_their_cue_and_wait_before_mixing() {
    let game = GameState::new(None, String::new(), String::new());
    for sequence in [879, 625, 711, 422] {
        assert_eq!(
            cue(
                &game,
                &SessionEvent::PlayerSequenceDelayed(sequence, 2),
                false
            ),
            cue(&game, &SessionEvent::PlayerSequence(sequence), false),
        );
    }
    assert_eq!(
        cue(
            &game,
            &SessionEvent::PlayerSequenceDelayed(u16::MAX, 2),
            false
        ),
        None
    );
    let mut voice = Voice::new(vec![1., 1.], 2);
    let mut first = vec![0.; HZ * 2 / 50 - 1];
    assert!(voice.mix(&mut first, 1.));
    assert!(first.iter().all(|x| *x == 0.));
    let mut last = [0.; 4];
    assert!(!voice.mix(&mut last, 1.));
    assert_eq!(last, [0., 0.45, 0.45, 0.]);
    let mut mixed = [0.25; 3];
    let mut waiting = Voice::new(vec![1.], 2);
    assert!(waiting.mix(&mut mixed, 1.));
    assert_eq!(mixed, [0.25; 3]);
}

#[test]
fn local_actions_play_distinct_non_silent_effects_without_a_cache() {
    let game = GameState::new(None, String::new(), String::new());
    for id in [
        879, 625, 621, 733, 883, 897, 422, 426, 711, 4230, 1667, 1062, 1074,
    ] {
        let event = SessionEvent::PlayerSequence(id);
        let action = cue(&game, &event, false).unwrap();
        assert_eq!(action, Cue::Action(id));
        let samples = render(action, None, 0);
        assert!(samples.iter().all(|s| s.is_finite()));
        assert!(samples.iter().any(|s| s.abs() > 0.1), "silent action {id}");
    }
    assert_ne!(fallback(Cue::Action(879)), fallback(Cue::Action(625)));
    let level = SessionEvent::Skill {
        skill: 1,
        level: 25,
        xp: 8000,
    };
    assert_eq!(cue(&game, &level, false), None);
    assert_eq!(cue(&game, &level, true), Some(Cue::Level));
    assert!(!fallback(Cue::Level).is_empty());
    assert!(render(Cue::Action(9999), None, 0).is_empty());
}

#[test]
fn door_sounds_require_nearby_same_plane_state_change() {
    let mut game = GameState::new(None, String::new(), String::new());
    let mut door = ObjectView {
        obj_id: 12348,
        x: game.player.x + 2,
        y: game.player.y,
        plane: 0,
        depleted: 0,
    };
    let update = |door| SessionEvent::ObjectUpdate(door);
    assert_eq!(cue(&game, &update(door), false), None);
    game.handle_event(SessionEvent::ObjectList(vec![door]));
    assert_eq!(cue(&game, &update(door), false), None);
    door.depleted = 1;
    assert_eq!(
        cue(&game, &update(door), false),
        Some(Cue::Door {
            object: 12348,
            open: true
        })
    );
    game.handle_event(update(door));
    door.depleted = 0;
    assert_eq!(
        cue(&game, &update(door), false),
        Some(Cue::Door {
            object: 12348,
            open: false
        })
    );
    game.player.plane = 1;
    assert_eq!(cue(&game, &update(door), false), None);
    game.player.plane = 0;
    game.player.x += 30;
    assert_eq!(cue(&game, &update(door), false), None);
}

pub(super) fn synthetic_effect() -> Vec<u8> {
    let mut w = PacketWriter::new();
    for (base, peak) in [(420, 500), (0, 0)] {
        w.write_u8(2); // sine
        w.write_u32(base);
        w.write_u32(peak);
        w.write_u8(2);
        for (t, v) in [(0, 65535), (65535, 0)] {
            w.write_u16(t);
            w.write_u16(v);
        }
    }
    w.write_bytes(&[0, 0, 0]); // no modulation or gate
    w.write_bytes(&[75, 64, 0, 0]); // one oscillator at the envelope frequency
    w.write_bytes(&[10, 40]); // echo
    w.write_u16(100);
    w.write_u16(20); // offset
    w.write_u8(0x10); // one filter zero pair
    w.write_bytes(&[0, 0, 0, 0, 0]);
    w.write_u16(1500);
    w.write_u16(2200);
    w.write_bytes(&[0; 9]); // remaining instruments absent
    w.write_u16(20);
    w.write_u16(40);
    w.as_bytes().to_vec()
}

#[test]
fn synthetic_cache_effect_decodes_envelopes_loops_filter_and_delay() {
    let data = synthetic_effect();
    let pcm = synth::decode(&data, 2).unwrap();
    assert_eq!(pcm.len(), HZ / 10 + 2 * HZ / 50);
    assert!(pcm[..HZ / 50].iter().all(|x| *x == 0.));
    assert!(pcm.iter().any(|x| x.abs() > 0.1));
    assert_eq!(&pcm[441..882], &pcm[882..1323]);
    assert!(synth::decode(&data[..data.len() - 1], 1).is_none());
    assert!(synth::decode(&[255; 1024], 1).is_none());
}

#[test]
fn frame_offsets_variants_and_mixing_use_source_ticks() {
    let seq = SeqDef {
        frame_lengths: vec![2, 4],
        sounds: vec![
            FrameSound {
                frame: 0,
                effects: vec![33],
                loops: 1,
                radius: 0,
            },
            FrameSound {
                frame: 1,
                effects: vec![53, 54],
                loops: 2,
                radius: 1,
            },
        ],
        ..Default::default()
    };
    let pcm = timeline(&seq, 1, |id, loops| match (id, loops) {
        (33, 1) => Some(vec![0.25; 1500]),
        (53, 2) => Some(vec![0.5; 4]),
        _ => None,
    });
    assert_eq!(pcm.len(), 1500);
    assert_eq!(pcm[1322], 0.25);
    assert_eq!(&pcm[1323..1327], &[0.75; 4]);
    assert_eq!(pcm[1327], 0.25);
}

#[test]
fn generic_attack_timeline_cannot_override_the_equipped_weapon_sound() {
    let seq = SeqDef {
        frame_lengths: vec![2],
        sounds: vec![FrameSound {
            frame: 0,
            effects: vec![2566],
            loops: 1,
            radius: 0,
        }],
        ..Default::default()
    };
    let read = |id, loops| {
        assert_eq!(loops, 1);
        match id {
            2566 => Some(vec![0.25]),
            2500 => Some(vec![0.75]),
            _ => panic!("unexpected effect {id}"),
        }
    };
    assert_eq!(
        render_original(Cue::Action(422), 0, Some(&seq), read),
        [0.25]
    );
    assert_eq!(
        render_original(
            Cue::Weapon {
                sequence: 422,
                sound: 2500
            },
            0,
            Some(&seq),
            read,
        ),
        [0.75]
    );
}

#[test]
fn delayed_cached_actions_play_frame_zero_immediately_and_delay_later_frames() {
    for first_length in [0, 1, 2] {
        let seq = SeqDef {
            frame_lengths: vec![first_length, 2],
            sounds: vec![
                FrameSound {
                    frame: 0,
                    effects: vec![33],
                    loops: 1,
                    radius: 0,
                },
                FrameSound {
                    frame: 1,
                    effects: vec![34],
                    loops: 1,
                    radius: 0,
                },
            ],
            ..Default::default()
        };
        for delay in [0, 2, 255] {
            let pcm = timeline_delayed(&seq, 0, delay, |id, _| {
                Some(vec![if id == 33 { 0.25 } else { 0.75 }])
            });
            let second =
                (usize::try_from(first_length).unwrap() + 1 + usize::from(delay)) * HZ / 50;
            assert_eq!(pcm[0], 0.25);
            assert!(pcm[1..second].iter().all(|sample| *sample == 0.));
            assert_eq!(&pcm[second..], [0.75]);
        }
    }
}

#[test]
fn effects_gain_resamples_overlaps_and_mutes_independently() {
    let shared = Shared {
        pcm: PcmQueue::new(8),
        gain: AtomicU32::new(70),
        stream_errors: AtomicUsize::new(0),
    };
    let mut input = [0.; 4];
    for _ in 0..2 {
        let mut v = Voice {
            samples: vec![0., 1.],
            index: 0.,
        };
        assert!(!v.mix(&mut input, 0.5));
    }
    assert_eq!(input, [0., 0.45, 0.9, 0.45]);
    for (volume, peak) in [(0, 0.), (50, 0.45), (100, 0.9), (255, 0.9)] {
        set_volume(&shared, volume);
        shared.pcm.push(&input, &input);
        let mut out = [0.0f32; 4];
        shared.pcm.output(
            &mut out,
            1,
            shared.gain.load(Ordering::Relaxed) as f32 / 100.,
        );
        assert_eq!(out[2], peak);
    }
}

#[test]
fn door_material_and_direction_choose_different_effects() {
    for (object, opening, closing) in [
        (12348, 62, 60),
        (36848, 62, 60),
        (3015, 67, 66),
        (36916, 67, 66),
        (3020, 71, 70),
        (3023, 71, 70),
    ] {
        for (open, id) in [(true, opening), (false, closing)] {
            let sound = Cue::Door { object, open };
            assert_eq!(direct_effect(sound, 0), Some(id));
            assert!(render(sound, None, 0).iter().any(|x| x.abs() > 0.1));
        }
    }
}

#[test]
fn falling_tree_plays_once_without_sounding_on_respawn() {
    let mut game = GameState::new(None, String::new(), String::new());
    for id in [1276, 1278, 3033, 3036, 2090] {
        let tree = ObjectView {
            obj_id: id,
            x: game.player.x,
            y: game.player.y,
            plane: 0,
            depleted: 0,
        };
        let cut = SessionEvent::ObjectUpdate(ObjectView {
            depleted: 1,
            ..tree
        });
        game.handle_event(SessionEvent::ObjectList(vec![tree]));
        assert_eq!(
            cue(&game, &cut, false),
            (id != 2090).then_some(Cue::TreeFall)
        );
        game.handle_event(cut.clone());
        assert_eq!(cue(&game, &cut, false), None);
        assert_eq!(cue(&game, &SessionEvent::ObjectUpdate(tree), false), None);
    }
    assert_eq!(direct_effect(Cue::TreeFall, 0), Some(2734));
    assert!(!render(Cue::TreeFall, None, 0).is_empty());
}

#[test]
fn weapon_effects_respect_equipment_and_special_attacks() {
    use rs2009_protocol::packets::InvItemView;
    let mut game = GameState::new(None, String::new(), String::new());
    let effect = |game: &GameState, id| {
        direct_effect(
            cue(game, &SessionEvent::PlayerSequence(id), false).unwrap(),
            0,
        )
    };
    assert_eq!(effect(&game, 422), Some(2566));
    for (item_id, sequence, expected) in [
        (1277, 422, 2500),
        (4153, 1665, 2714),
        (841, 426, 2700),
        (9185, 4230, 2700),
        (1215, 1062, 2537),
        (4153, 1667, 2715),
        (861, 1074, 2545),
    ] {
        game.equipment = vec![InvItemView {
            slot: 0,
            item_id,
            amount: 1,
            name: String::new(),
        }];
        assert_eq!(effect(&game, sequence), Some(expected));
        assert_eq!(effect(&game, 879), Some(3037));
    }
    assert_eq!(
        (0..7)
            .map(|i| direct_effect(Cue::Action(879), i).unwrap())
            .collect::<Vec<_>>(),
        [3037, 3038, 3039, 3040, 3041, 3042, 3037]
    );
    assert_eq!(direct_effect(Cue::Action(625), 5), Some(3225));
}

#[test]
fn weapon_effect_table_covers_only_weapons_with_configured_attack_audio() {
    let raw: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../../../game/data/item_configs.json")).unwrap();
    let mut expected = std::collections::HashMap::<u16, u16>::new();
    for row in raw {
        if row["equipment_slot"] == "3" {
            if let Some(effects) = row["attack_audios"].as_str() {
                expected.insert(
                    row["id"].as_str().unwrap().parse().unwrap(),
                    effects.split(',').next().unwrap().parse().unwrap(),
                );
            }
        }
    }
    for id in 0..=u16::MAX {
        assert_eq!(
            weapons::attack(id),
            expected.get(&id).copied(),
            "weapon {id}"
        );
    }
}

#[test]
fn zero_loop_local_sequence_sound_is_silent() {
    let seq = SeqDef {
        frame_lengths: vec![3],
        sounds: vec![FrameSound {
            frame: 0,
            effects: vec![100],
            loops: 0,
            radius: 0,
        }],
        ..Default::default()
    };
    assert!(timeline(&seq, 0, |_, _| panic!("unexpected effect read")).is_empty());
}

#[test]
fn gate_intervals_use_fixed_point_sample_counts() {
    let mut w = PacketWriter::new();
    let mut envelope = |base, value| {
        w.write_u8(1);
        w.write_u32(base);
        w.write_u32(base);
        w.write_u8(1);
        w.write_u16(0);
        w.write_u16(value);
    };
    envelope(100, 0); // square wave
    envelope(0, 65535); // full volume
    w.write_bytes(&[0, 0]); // no modulation
    for _ in 0..2 {
        // 512 fixed units = 2 samples
        w.write_u8(1);
        w.write_u32(512);
        w.write_u32(512);
        w.write_u8(1);
        w.write_u16(0);
        w.write_u16(0);
    }
    w.write_bytes(&[50, 64, 0, 0, 0, 0]);
    w.write_u16(100);
    w.write_bytes(&[0; 16]); // start, filter, 9 absent instruments, loop points
    let pcm = synth::decode(w.as_bytes(), 1).unwrap();
    assert_eq!(
        pcm[..8].iter().map(|x| x.abs() > 0.1).collect::<Vec<_>>(),
        [false, true, true, false, false, true, true, false]
    );
}

#[test]
fn door_prefers_its_local_index_four_effect_and_falls_back_for_missing_files() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("rs2009-synthetic-sfx-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // A cache with a single uncompressed group for opening a metal door.
    let data = synthetic_effect();
    let mut block = vec![0; 1040];
    block[520..528].copy_from_slice(&[0, 71, 0, 0, 0, 0, 0, 4]);
    block[529..533].copy_from_slice(&(data.len() as u32).to_be_bytes());
    block[533..533 + data.len()].copy_from_slice(&data);
    let mut index = vec![0; 71 * 6];
    index.extend([0, 0, (data.len() + 5) as u8, 0, 0, 1]);
    fs::write(dir.join("main_file_cache.dat2"), block).unwrap();
    fs::write(dir.join("main_file_cache.idx4"), index).unwrap();
    let cache = DiskCache::open(&dir).unwrap();
    let open = Cue::Door {
        object: 3021,
        open: true,
    };
    let close = Cue::Door {
        object: 3021,
        open: false,
    };
    let opened = render(open, Some(&cache), 0);
    let closed = render(close, Some(&cache), 0);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(opened, synth::decode(&data, 1).unwrap());
    assert_ne!(opened, fallback(open));
    assert_eq!(closed, fallback(close));
}

#[test]
fn frame_sounds_continue_after_six_seconds() {
    let seq = SeqDef {
        frame_lengths: vec![200, 200, 1],
        sounds: vec![FrameSound {
            frame: 2,
            effects: vec![3220],
            loops: 2,
            radius: 0,
        }],
        ..Default::default()
    };
    let pcm = timeline(&seq, 0, |id, loops| {
        assert_eq!((id, loops), (3220, 2));
        Some(vec![0.75; 3])
    });
    assert_eq!(pcm.len(), HZ * 8 + HZ / 50 + 3);
    assert!(pcm[..HZ * 8 + HZ / 50].iter().all(|x| *x == 0.));
    assert_eq!(pcm[HZ * 8 + HZ / 50..], [0.75; 3]);
}

#[test]
fn cooking_uses_the_original_frying_effect_for_range_and_fire() {
    for sequence in [883, 897] {
        assert_eq!(direct_effect(Cue::Action(sequence), 0), Some(2577));
    }
}

#[test]
#[ignore = "requires authorized original index-4 effects in RS2009_CACHE"]
fn original_action_effects_render_from_cache_without_procedural_fallback() {
    let dir = std::env::var_os("RS2009_CACHE").expect("set RS2009_CACHE to the cache directory");
    let cache = DiskCache::open(Path::new(&dir)).unwrap();
    let mut cases = vec![(Cue::TreeFall, 0, 2734, 1)];
    for (object, open_id, close_id) in [(12348, 62, 60), (3015, 67, 66), (3020, 71, 70)] {
        cases.push((Cue::Door { object, open: true }, 0, open_id, 1));
        cases.push((
            Cue::Door {
                object,
                open: false,
            },
            0,
            close_id,
            1,
        ));
    }
    for (sequence, ids, loops) in [
        (879, vec![3037, 3038, 3039, 3040, 3041, 3042], 2),
        (625, vec![3220, 3221, 3222, 3223, 3224, 3225], 2),
        (621, vec![4995, 4992, 4990, 4991, 4994, 4993], 2),
        (733, vec![2597], 2),
        (883, vec![2577], 1),
        (897, vec![2577], 1),
        (422, vec![2566], 1),
        (1665, vec![2714], 1),
        (1667, vec![2715], 1),
        (1062, vec![2537], 1),
        (1074, vec![2545], 1),
    ] {
        for (variation, id) in ids.into_iter().enumerate() {
            cases.push((Cue::Action(sequence), variation, id, loops));
        }
    }
    let configured = (0..=u16::MAX)
        .filter_map(weapons::attack)
        .collect::<std::collections::BTreeSet<_>>();
    for sound in configured {
        cases.push((
            Cue::Weapon {
                sequence: 422,
                sound,
            },
            0,
            sound,
            1,
        ));
    }
    for (cue, variation, id, loops) in cases {
        let raw = cache
            .read_data(4, id)
            .unwrap_or_else(|err| panic!("effect {id}: {err}"));
        let expected = synth::decode(&raw, loops).unwrap_or_else(|| panic!("effect {id}"));
        assert!(expected.iter().any(|x| *x != 0.), "silent effect {id}");
        assert_eq!(render(cue, Some(&cache), variation), expected, "{cue:?}");
        assert_ne!(expected, fallback(cue), "{cue:?}");
    }
}

#[test]
fn explicit_spell_sounds_replace_generic_magic_and_keep_server_timing() {
    let game = GameState::new(None, String::new(), String::new());
    let action = rs2009_protocol::packets::SpellSequence {
        sequence: 711,
        cast_sound: 220,
        impact_sound: 227,
        cast_delay: 20,
        impact_delay: 320,
        repeats: 1,
    };
    let event = SessionEvent::SpellSequence(action);
    assert_eq!(cue(&game, &event, false), None);
    assert_eq!(
        event_cues(&game, &event, false),
        vec![
            (
                Cue::Effect {
                    id: 220,
                    repeats: 1
                },
                20
            ),
            (
                Cue::Effect {
                    id: 227,
                    repeats: 1
                },
                320
            ),
        ]
    );
    for (effect, _) in event_cues(&game, &event, false) {
        assert!(render(effect, None, 0).is_empty());
    }
    let mut impact = Voice::new(vec![1.], action.impact_delay);
    let mut before = vec![0.; HZ * 320 / 50];
    assert!(impact.mix(&mut before, 1.));
    assert!(before.iter().all(|sample| *sample == 0.));
    let mut after = [0.; 1];
    assert!(!impact.mix(&mut after, 1.));
    assert_eq!(after, [0.45]);
}

#[test]
fn explicit_effects_use_original_samples_and_repeats_without_missing_file_fallback() {
    use std::fs;
    let dir =
        std::env::temp_dir().join(format!("rs2009-explicit-spell-sfx-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let data = synthetic_effect();
    let mut block = vec![0; 1040];
    block[520..528].copy_from_slice(&[0, 71, 0, 0, 0, 0, 0, 4]);
    block[529..533].copy_from_slice(&(data.len() as u32).to_be_bytes());
    block[533..533 + data.len()].copy_from_slice(&data);
    let mut index = vec![0; 71 * 6];
    index.extend([0, 0, (data.len() + 5) as u8, 0, 0, 1]);
    fs::write(dir.join("main_file_cache.dat2"), block).unwrap();
    fs::write(dir.join("main_file_cache.idx4"), index).unwrap();
    let cache = DiskCache::open(&dir).unwrap();
    for repeats in [1, 2, 3] {
        let effect = Cue::Effect { id: 71, repeats };
        assert_eq!(
            render(effect, Some(&cache), 0),
            synth::decode(&data, repeats).unwrap()
        );
    }
    assert!(render(Cue::Effect { id: 72, repeats: 1 }, Some(&cache), 0).is_empty());
    for (repeats, delay) in [(1, 2), (3, 320)] {
        let mut runtime = Runtime::default();
        let effect = rs2009_protocol::packets::PositionalEffect {
            sound: 71,
            x: 2,
            y: 3,
            plane: 0,
            radius: 8,
            repeats,
            delay,
        };
        runtime.command(Command::Positional(effect), Some(&cache), &mut 0);
        let (samples, intrinsic) = synth::decode_with_start(&data, repeats).unwrap();
        let prefix = (usize::from(delay) + usize::from(intrinsic)) * (HZ / 50);
        let mut actual = vec![0.; prefix + samples.len()];
        runtime.mix(&mut actual, 1.);
        assert!(actual[..prefix].iter().all(|sample| *sample == 0.));
        let gain = 0.5; // source (2,3), listener (0,0), radius 8
        let expected: Vec<_> = samples
            .into_iter()
            .map(|sample| sample * gain * 0.45)
            .collect();
        assert_eq!(actual[prefix..], expected);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn runtime_commands_keep_controls_when_muted_and_compare_previous_position() {
    let mut game = GameState::new(None, String::new(), String::new());
    game.options.effects = 0;
    let commands = event_commands(
        &game,
        &SessionEvent::PlayerSequenceDelayed(u16::MAX, 7),
        false,
    );
    assert!(commands.contains(&Command::Enabled(false)));
    assert!(commands.contains(&Command::Action {
        actor: Actor::Local,
        id: u16::MAX,
        delay: 7,
        cue: None
    }));
    let position = |x| SessionEvent::PlayerPos {
        x,
        y: game.player.y,
        plane: game.player.plane,
    };
    assert!(!event_commands(&game, &position(game.player.x), false)
        .contains(&Command::Movement(Actor::Local)));
    assert!(event_commands(&game, &position(game.player.x + 1), false)
        .contains(&Command::Movement(Actor::Local)));
    assert!(event_commands(
        &game,
        &SessionEvent::Options(rs2009_protocol::options::Options {
            effects: 50,
            ..Default::default()
        }),
        false
    )
    .ends_with(&[Command::Enabled(true)]));
}

#[test]
fn remote_and_spell_events_reach_actor_runtime_with_independent_explicit_effects() {
    let game = GameState::new(None, String::new(), String::new());
    for (event, delay) in [
        (SessionEvent::RemoteSequence("bob".into(), 879), 0),
        (SessionEvent::RemoteSequenceDelayed("bob".into(), 879, 7), 7),
    ] {
        assert!(
            event_commands(&game, &event, false).contains(&Command::Action {
                actor: Actor::Remote("bob".into()),
                id: 879,
                delay,
                cue: Some(Cue::Action(879)),
            })
        );
    }
    let spell = rs2009_protocol::packets::SpellSequence {
        sequence: 711,
        cast_sound: 220,
        impact_sound: 227,
        cast_delay: 20,
        impact_delay: 320,
        repeats: 1,
    };
    let commands = event_commands(&game, &SessionEvent::SpellSequence(spell), false);
    assert!(commands.ends_with(&[
        Command::Action {
            actor: Actor::Local,
            id: 711,
            delay: 0,
            cue: None
        },
        Command::Independent(
            Cue::Effect {
                id: 220,
                repeats: 1
            },
            20
        ),
        Command::Independent(
            Cue::Effect {
                id: 227,
                repeats: 1
            },
            320
        ),
    ]));
}

#[test]
fn intrinsic_start_uses_instrument_and_loop_metadata_instead_of_sample_silence() {
    let mut data = synthetic_effect();
    data[47..49].copy_from_slice(&215u16.to_be_bytes());
    let n = data.len();
    for (begin, end, expected) in [(0u16, 0u16, 10), (60, 80, 3), (0, 80, 0)] {
        data[n - 4..n - 2].copy_from_slice(&begin.to_be_bytes());
        data[n - 2..n].copy_from_slice(&end.to_be_bytes());
        let raw = synth::decode(&data, 1).unwrap();
        let (trimmed, start) = synth::decode_with_start(&data, 1).unwrap();
        assert_eq!(start, expected);
        assert_eq!(&raw[usize::from(start) * HZ / 50..], &trimmed);
    }
}

#[test]
fn positional_events_queue_exactly_one_effect_and_spell_animation_is_silent() {
    let mut game = GameState::new(None, String::new(), String::new());
    let effect = rs2009_protocol::packets::PositionalEffect {
        sound: 220,
        x: 3200,
        y: 3202,
        plane: 0,
        radius: 8,
        repeats: 1,
        delay: 20,
    };
    let event = SessionEvent::PositionalEffect(effect);
    let commands = event_commands(&game, &event, false);
    assert_eq!(commands.len(), 3);
    assert_eq!(commands[2], Command::Positional(effect));
    let old_position = (game.player.x, game.player.y, game.player.plane);
    game.handle_event(event);
    assert_eq!(
        (game.player.x, game.player.y, game.player.plane),
        old_position
    );
    let commands = event_commands(&game, &SessionEvent::SpellAnimation(711), false);
    assert_eq!(commands.len(), 3);
    assert_eq!(
        commands[2],
        Command::Action {
            actor: Actor::Local,
            id: 711,
            delay: 0,
            cue: None,
        }
    );
}
