use super::*;
use rs2009_protocol::{model::FrameSound, packets::ObjectView, PacketWriter};

#[test]
fn local_actions_play_distinct_non_silent_effects_without_a_cache() {
    let game = GameState::new(None, String::new(), String::new());
    for id in [
        879, 625, 621, 733, 897, 422, 426, 711, 4230, 1667, 1062, 1074,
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

fn synthetic_effect() -> Vec<u8> {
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
        (33, 1) => Some(vec![0.25; 1000]),
        (53, 2) => Some(vec![0.5; 4]),
        _ => None,
    });
    assert_eq!(pcm[881], 0.25);
    assert_eq!(&pcm[882..886], &[0.75; 4]);
    assert_eq!(pcm[886], 0.25);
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
        assert_eq!(effect(&game, 879), Some(3038));
    }
    assert_eq!(
        (0..6)
            .map(|i| direct_effect(Cue::Action(879), i).unwrap())
            .collect::<Vec<_>>(),
        [3038, 3039, 3040, 3041, 3042, 3038]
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
