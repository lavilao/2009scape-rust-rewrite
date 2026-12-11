//! Cache-backed artwork for the resizable HUD (interface 746).

use crate::app::{draw_centered, draw_stone_panel};
use crate::render::{pack, Font, Screen, BLACK, GOLD, WHITE};
use crate::sprites::SpriteCache;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Orb {
    Health,
    Prayer,
    Run,
    Summoning,
}

impl Orb {
    pub(crate) fn bounds(self, width: i32) -> [i32; 4] {
        // Interface 746:13–16 are right-anchored within its minimap container.
        let (right, top) = match self {
            Self::Health => (152, 38),
            Self::Prayer => (155, 74),
            Self::Run => (143, 107),
            Self::Summoning => (120, 136),
        };
        [width - right - 57, top, 57, 34]
    }
}

pub(crate) fn draw_map_frame(sprites: &mut SpriteCache, screen: &mut Screen) {
    let w = screen.width as i32;
    sprites.draw_named(screen, "map_ring", 0, w - 164, 0);
    sprites.draw_named(screen, "compass_ring", 0, w - 169, 0);
    let (Some(compass), Some(mask)) = (sprites.pack_named("compass"), sprites.pack(1186)) else {
        return;
    };
    let Some(shape) = mask.children.first() else {
        return;
    };
    // The map is currently north-up, so use the original compass at angle 0.
    // Sprite 1186 is a stencil, not the artwork to draw in the empty ring.
    let (mx, my) = (w - 164, 5);
    SpriteCache::draw_where(
        screen,
        &compass,
        0,
        mx + (i32::from(mask.max_width) - i32::from(compass.max_width)) / 2,
        my + (i32::from(mask.max_height) - i32::from(compass.max_height)) / 2,
        |x, y| {
            let sx = x - mx - i32::from(shape.offset_x);
            let sy = y - my - i32::from(shape.offset_y);
            (0..i32::from(shape.width)).contains(&sx)
                && (0..i32::from(shape.height)).contains(&sy)
                && shape.pixels[(sy * i32::from(shape.width) + sx) as usize] != 0
        },
    );
}

pub(crate) fn draw_orb(
    sprites: &mut SpriteCache,
    screen: &mut Screen,
    font: &mut Font,
    orb: Orb,
    value: u8,
    percent: u8,
    enabled: bool,
) {
    let [x, y, w, h] = orb.bounds(screen.width as i32);
    // Interfaces 747–750 use one run graphic and three layered orbs.
    let shown = if orb == Orb::Run {
        // CS2 script 1741 swaps these two run-button graphics.
        let art = if enabled { 1457 } else { 423 };
        sprites.draw_pack(screen, art, 0, x, y)
    } else {
        let (orb_fill, icon, icon_x) = match orb {
            Orb::Health => (1208, 1197, 7),
            Orb::Prayer => (1209, 1198, 6),
            Orb::Summoning => (1244, 1200, 6),
            Orb::Run => unreachable!(),
        };
        sprites.draw_pack(screen, 1206, 0, x, y)
            && sprites.draw_pack(screen, orb_fill, 0, x + 1, y + 1)
            && sprites.draw_pack(screen, icon, 0, x + icon_x, y + 7)
    };
    let text = if shown {
        value.to_string()
    } else {
        draw_stone_panel(screen, [x, y, w, h]);
        let label = match orb {
            Orb::Health => "HP",
            Orb::Prayer => "Pray",
            Orb::Run => "Run",
            Orb::Summoning => "Summ",
        };
        format!("{label} {value}")
    };
    let center = x + if shown { 42 } else { w / 2 };
    let top = y + if shown { 15 } else { 9 };
    let color = if shown {
        value_color(percent)
    } else if enabled {
        GOLD
    } else {
        WHITE
    };
    draw_centered(screen, font, center + 1, top + 1, 12, BLACK, &text);
    draw_centered(screen, font, center, top, 12, color, &text);
}

fn value_color(percent: u8) -> u32 {
    let v = u16::from(percent.min(100));
    let red = (((100 - v) * 255) / 50).min(255) as u8;
    let green = ((v * 255) / 50).min(255) as u8;
    pack(red, green, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orb_positions_anchor_to_the_right_and_low_values_turn_red() {
        assert_eq!(Orb::Run.bounds(765), [565, 107, 57, 34]);
        assert_eq!(Orb::Run.bounds(1024), [824, 107, 57, 34]);
        assert_eq!(value_color(0), 0xffff0000);
        assert_eq!(value_color(50), 0xffffff00);
        assert_eq!(value_color(100), 0xff00ff00);
    }
}
