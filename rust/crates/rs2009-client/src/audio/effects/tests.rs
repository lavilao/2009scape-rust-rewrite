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
    assert_eq!(cue(&game, &update(door), false), Some(Cue::Door(true)));
    game.handle_event(update(door));
    door.depleted = 0;
    assert_eq!(cue(&game, &update(door), false), Some(Cue::Door(false)));
    game.player.plane = 1;
    assert_eq!(cue(&game, &update(door), false), None);
    game.player.plane = 0;
    game.player.x += 30;
    assert_eq!(cue(&game, &update(door), false), None);
}

#[test]
fn synthetic_cache_effect_decodes_envelopes_loops_filter_and_delay() {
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
    let data = w.as_bytes();
    let pcm = synth::decode(data, 2).unwrap();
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
        (54, 2) => Some(vec![0.5; 4]),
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
