//! RT4 actor yaw and directional stride selection (`NpcList.processMovement`
//! and `processFacing`). The model faces -Z (south) at yaw 0.

use std::cmp::Ordering::{Equal, Greater, Less};

pub(crate) const FULL_TURN: i32 = 2048;

fn step_yaw(dx: i32, dy: i32) -> Option<u16> {
    // World X increases east, world Y (GPU Z) increases north.
    Some(match (dx.cmp(&0), dy.cmp(&0)) {
        (Equal, Less) => 0,
        (Less, Less) => 256,
        (Less, Equal) => 512,
        (Less, Greater) => 768,
        (Equal, Greater) => 1024,
        (Greater, Greater) => 1280,
        (Greater, Equal) => 1536,
        (Greater, Less) => 1792,
        (Equal, Equal) => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stride {
    Forward,
    Clockwise,
    Backward,
    Counterclockwise,
}

#[derive(Debug, Default)]
pub(crate) struct ActorHeading {
    yaw: u16,
    target: u16,
    cycle_ms: f32,
}

impl ActorHeading {
    pub(crate) fn follow_step(&mut self, dx: i32, dy: i32) {
        if let Some(yaw) = step_yaw(dx, dy) {
            self.target = yaw;
        }
    }

    pub(crate) fn yaw(&self) -> u16 {
        self.yaw
    }

    pub(crate) fn stop_turning(&mut self) {
        self.target = self.yaw;
    }

    pub(crate) fn aligned(&self) -> bool {
        self.target == self.yaw
    }

    fn remaining_turn(&self) -> i32 {
        let delta = (i32::from(self.target) - i32::from(self.yaw)).rem_euclid(FULL_TURN);
        if delta > 1024 {
            delta - FULL_TURN
        } else {
            delta
        }
    }

    pub(crate) fn stride(&self) -> Stride {
        match self.remaining_turn() {
            -256..=256 => Stride::Forward,
            257..=767 => Stride::Clockwise,
            -768..=-257 => Stride::Counterclockwise,
            _ => Stride::Backward,
        }
    }

    /// The standard RT4 actor turns at 32 angle units per 20 ms client
    /// cycle. Keep partial cycles across redraws and cross the wrap seam
    /// by the shortest arc, without stepping past the target.
    pub(crate) fn advance(&mut self, delta_ms: f32) {
        self.cycle_ms += delta_ms.max(0.0);
        let cycles = (self.cycle_ms / 20.0) as i32;
        self.cycle_ms %= 20.0;
        let limit = cycles.saturating_mul(32).min(1024);
        let turn = self.remaining_turn().clamp(-limit, limit);
        self.yaw = (i32::from(self.yaw) + turn).rem_euclid(FULL_TURN) as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rt4_waypoint_headings() {
        for (dx, dy, yaw) in [
            (0, -1, 0),
            (-1, -1, 256),
            (-1, 0, 512),
            (-1, 1, 768),
            (0, 1, 1024),
            (1, 1, 1280),
            (1, 0, 1536),
            (1, -1, 1792),
        ] {
            assert_eq!(step_yaw(dx, dy), Some(yaw));
        }
        assert_eq!(step_yaw(0, 0), None);
    }

    #[test]
    fn shortest_turn_carries_partial_cycles_and_stops_at_the_target() {
        let mut heading = ActorHeading::default();
        heading.follow_step(1, 0);
        assert_eq!(heading.stride(), Stride::Counterclockwise);
        heading.advance(12.0);
        assert_eq!(heading.yaw(), 0);
        heading.advance(8.0);
        assert_eq!(heading.yaw(), 2016);
        heading.follow_step(0, 0); // standing still does not choose a yaw
        heading.advance(500.0);
        assert_eq!(heading.yaw(), 1536);
        assert!(heading.aligned());
        heading.follow_step(0, -1);
        assert_eq!(heading.stride(), Stride::Clockwise);
        heading.advance(1000.0);
        assert_eq!(heading.yaw(), 0);
        heading.follow_step(0, 1);
        assert_eq!(heading.stride(), Stride::Backward);
        heading.advance(20.0); // the 180-degree tie turns forward in angle space
        assert_eq!(heading.yaw(), 32);
    }
}
