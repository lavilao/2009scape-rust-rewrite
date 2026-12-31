//! Action selection and client-cycle playback from RT4 Player.animate and
//! NpcList.method879. Movement supplies the pose while an action is delayed.
use rs2009_protocol::model::SeqDef;
use std::sync::Arc;

#[derive(Debug)]
struct Playing {
    id: u16,
    sequence: Arc<SeqDef>,
    frame: usize,
    frame_cycle: u32,
    loops: u32,
    delay: u8,
}

#[derive(Debug, Default)]
pub(crate) struct ActionSequence {
    playing: Option<Playing>,
    partial_ms: f32,
}

impl ActionSequence {
    /// Apply the original same-ID replay rules before the replacement-priority
    /// check. A cancellation always succeeds, including during a delay.
    pub(crate) fn request(&mut self, id: u16, delay: u8, sequence: Arc<SeqDef>) -> bool {
        if id == u16::MAX {
            self.playing = None;
            return true;
        }
        if let Some(current) = &mut self.playing {
            if current.id == id {
                match sequence.replay_mode {
                    1 => {
                        current.frame = 0;
                        current.frame_cycle = 0;
                        current.loops = 0;
                        current.delay = delay;
                    }
                    2 => current.loops = 0,
                    _ => {}
                }
                return true;
            }
            if sequence.priority < current.sequence.priority {
                return false;
            }
        }
        self.playing = Some(Playing {
            id,
            sequence,
            frame: 0,
            frame_cycle: 0,
            loops: 0,
            delay,
        });
        true
    }

    pub(crate) fn id(&self) -> Option<u16> {
        self.playing.as_ref().map(|playing| playing.id)
    }

    /// PathingEntity.move and method2683 cancel interruptible actions as soon
    /// as a new movement update is received, including during their delay.
    pub(crate) fn movement_received(&mut self) {
        if self
            .playing
            .as_ref()
            .is_some_and(|playing| playing.sequence.new_movement_mode == 1)
        {
            self.playing = None;
        }
    }

    pub(crate) fn visible_frame(&self) -> Option<(usize, u32)> {
        let playing = self.playing.as_ref()?;
        if playing.delay != 0 {
            return None;
        }
        Some((
            playing.frame,
            *playing.sequence.frame_ids.get(playing.frame)?,
        ))
    }

    pub(crate) fn advance(&mut self, delta_ms: f32) {
        if !delta_ms.is_finite() || delta_ms <= 0.0 {
            return;
        }
        self.partial_ms += delta_ms;
        let ticks = (self.partial_ms / 20.0).floor() as u64;
        self.partial_ms %= 20.0;
        for _ in 0..ticks {
            let Some(playing) = &mut self.playing else {
                break;
            };
            if playing.delay != 0 {
                playing.delay -= 1;
                continue;
            }
            if playing.sequence.frame_ids.is_empty() {
                self.playing = None;
                break;
            }
            playing.frame_cycle += 1;
            let length = playing
                .sequence
                .frame_lengths
                .get(playing.frame)
                .copied()
                .unwrap_or(0);
            // The original increments first and compares strictly greater.
            // Later frames begin at cycle 1, while the first begins at 0.
            if playing.frame_cycle > length {
                playing.frame_cycle = 1;
                playing.frame += 1;
            }
            if playing.frame >= playing.sequence.frame_ids.len() {
                playing.loops += 1;
                let rewind = playing.sequence.replay_offset.map(usize::from);
                let next = rewind.and_then(|rewind| playing.frame.checked_sub(rewind));
                if playing.loops >= u32::from(playing.sequence.max_loops)
                    || !next.is_some_and(|frame| frame < playing.sequence.frame_ids.len())
                {
                    self.playing = None;
                    break;
                }
                playing.frame = next.unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sequence(priority: u8, replay_mode: u8) -> Arc<SeqDef> {
        Arc::new(SeqDef {
            frame_ids: vec![0x10001, 0x10002, 0x10003],
            frame_lengths: vec![2, 2, 2],
            priority,
            replay_mode,
            replay_offset: Some(2),
            max_loops: 2,
            ..Default::default()
        })
    }

    #[test]
    fn priority_applies_while_pending_and_cancellation_always_wins() {
        let mut action = ActionSequence::default();
        action.request(10, 12, sequence(7, 1));
        assert!(!action.request(11, 0, sequence(6, 1)));
        assert_eq!(action.id(), Some(10));
        assert_eq!(action.visible_frame(), None);
        action.advance(239.0);
        assert_eq!(action.visible_frame(), None);
        action.advance(1.0);
        assert_eq!(action.visible_frame(), Some((0, 0x10001)));
        assert!(action.request(11, 1, sequence(7, 1)));
        assert!(action.request(u16::MAX, 255, sequence(0, 0)));
        action.advance(1000.0);
        assert_eq!(action.id(), None);
    }

    #[test]
    fn exact_frame_boundaries_and_tail_replays_use_original_cycles() {
        let mut action = ActionSequence::default();
        action.request(10, 0, sequence(5, 1));
        action.advance(40.0);
        assert_eq!(action.visible_frame(), Some((0, 0x10001)));
        action.advance(20.0);
        assert_eq!(action.visible_frame(), Some((1, 0x10002)));
        action.advance(40.0);
        assert_eq!(action.visible_frame(), Some((2, 0x10003)));
        action.advance(40.0);
        assert_eq!(action.visible_frame(), Some((1, 0x10002)));
        action.advance(80.0);
        assert_eq!(action.id(), None);
    }

    #[test]
    fn same_id_restart_resets_frames_delay_and_loops() {
        let mut action = ActionSequence::default();
        let definition = sequence(5, 1);
        action.request(10, 0, definition.clone());
        action.advance(180.0);
        assert_eq!(action.playing.as_ref().unwrap().loops, 1);
        action.request(10, 3, definition);
        let playing = action.playing.as_ref().unwrap();
        assert_eq!(
            (
                playing.frame,
                playing.frame_cycle,
                playing.loops,
                playing.delay
            ),
            (0, 0, 0, 3)
        );
        assert_eq!(action.visible_frame(), None);
    }

    #[test]
    fn same_id_mode_two_only_resets_replay_count_and_mode_zero_changes_nothing() {
        for mode in [0, 2] {
            let mut action = ActionSequence::default();
            let definition = sequence(5, mode);
            action.request(10, 0, definition.clone());
            action.advance(180.0);
            let before = action.playing.as_ref().unwrap();
            let frame = before.frame;
            let cycle = before.frame_cycle;
            assert_eq!(before.loops, 1);
            action.request(10, 255, definition);
            let after = action.playing.as_ref().unwrap();
            assert_eq!(
                (after.frame, after.frame_cycle, after.delay),
                (frame, cycle, 0)
            );
            assert_eq!(after.loops, if mode == 2 { 0 } else { 1 });
        }
    }

    #[test]
    fn missing_and_invalid_rewind_end_instead_of_restarting_at_zero() {
        for rewind in [None, Some(0), Some(4)] {
            let mut action = ActionSequence::default();
            let mut definition = (*sequence(5, 1)).clone();
            definition.replay_offset = rewind;
            action.request(10, 0, Arc::new(definition));
            action.advance(140.0);
            assert_eq!(action.id(), None);
        }
    }

    #[test]
    fn new_movement_only_cancels_mode_one_including_delayed_actions() {
        for mode in [0, 1, 2] {
            for delay in [0, 10] {
                let mut action = ActionSequence::default();
                let mut definition = (*sequence(5, 1)).clone();
                definition.new_movement_mode = mode;
                action.request(10, delay, Arc::new(definition));
                action.movement_received();
                assert_eq!(action.id(), (mode != 1).then_some(10));
            }
        }
    }

    #[test]
    fn movement_before_a_new_action_does_not_cancel_the_later_request() {
        let mut action = ActionSequence::default();
        let mut definition = (*sequence(5, 1)).clone();
        definition.new_movement_mode = 1;
        let definition = Arc::new(definition);
        action.request(10, 0, definition.clone());
        action.movement_received();
        assert_eq!(action.id(), None);
        assert!(action.request(11, 2, definition));
        assert_eq!(action.id(), Some(11));
        assert_eq!(action.visible_frame(), None);
    }
}
