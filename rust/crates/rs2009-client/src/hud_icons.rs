//! Cache-backed artwork shared by fixed (548) and resizable (746) frames.

use crate::app::{draw_centered, draw_stone_panel};
use crate::game::chat::{Channel, FILTERS};
use crate::render::{pack, Font, Screen, BLACK, WHITE};
use crate::sprites::SpriteCache;

/// Interfaces 752 and 751 occupy a 519x142 chat area and 519x23 footer.
/// Leave room for the client's existing gameplay tab strip below them.
pub(crate) fn chatbox_rect(width: i32, height: i32, bottom_inset: i32) -> [i32; 4] {
    [
        0,
        (height - bottom_inset - 165).max(0),
        (width - 212).clamp(0, 519),
        165,
    ]
}

pub(crate) fn chat_content_rect([x, y, w, _]: [i32; 4]) -> [i32; 4] {
    // 752:8 is inset 6px horizontally and 7px from the top. Its size
    // modes subtract 12 from the 519x142 paper on both axes.
    [x + 6 * w / 519, y + 7, 507 * w / 519, 130]
}

pub(crate) fn channel_rect([x, y, w, _]: [i32; 4], i: usize) -> [i32; 4] {
    let left = 5 + i as i32 * 57;
    let right = if i == 7 { 515 } else { left + 56 };
    [
        x + left * w / 519,
        y + 143,
        right * w / 519 - left * w / 519,
        22,
    ]
}

pub(crate) fn draw_chatbox(
    sprites: &mut SpriteCache,
    screen: &mut Screen,
    font: &mut Font,
    rect @ [x, y, w, _]: [i32; 4],
    active: Option<Channel>,
) {
    if w <= 0 {
        return;
    }
    // Index-8 packs verified against interface 752 and its CS2-controlled
    // footer. Narrow windows scale horizontally to retain both borders.
    if !draw_chat_art(sprites, screen, 1017, [x, y, w, 142]) {
        draw_stone_panel(screen, [x, y, w, 142]);
        screen.fill_rect(x + 5, y + 5, w - 10, 132, pack(216, 196, 155));
    }
    if !draw_chat_art(sprites, screen, 1018, [x, y + 142, w, 23]) {
        screen.fill_rect(x, y + 142, w, 23, pack(34, 29, 20));
    }
    let [content_x, content_y, content_w, _] = chat_content_rect(rect);
    screen.fill_rect(
        content_x + 1,
        content_y + 113,
        content_w - 2,
        1,
        pack(128, 118, 96),
    );

    // Assist and reporting have no local service. Keep both muted.
    for (i, label) in [
        "All",
        "Game",
        "Public",
        "Private",
        "Clan",
        "Trade",
        "Assist",
        "Report Abuse",
    ]
    .into_iter()
    .enumerate()
    {
        let button @ [bx, by, bw, bh] = channel_rect(rect, i);
        let selected = FILTERS.get(i) == Some(&active);
        let art = if i == 7 { 1024 } else { 1019 };
        if !draw_chat_art(sprites, screen, art, button) {
            screen.rect_outline(bx, y + 143, bw, 22, pack(85, 75, 55));
        }
        if selected {
            screen.blend_rect(bx, by, bw, bh, pack(165, 114, 43), 90);
            screen.rect_outline(bx, by, bw, bh, pack(215, 173, 94));
        }
        let text = font.fit_prefix(10, false, label, (bw - 4).max(0));
        draw_centered(
            screen,
            font,
            bx + bw / 2,
            y + 149,
            10,
            if selected {
                pack(255, 223, 143)
            } else if i < FILTERS.len() {
                WHITE
            } else {
                pack(180, 174, 159)
            },
            text,
        );
    }
}

fn draw_chat_art(
    sprites: &mut SpriteCache,
    screen: &mut Screen,
    group: u16,
    rect: [i32; 4],
) -> bool {
    let Some(pack) = sprites.pack(group) else {
        return false;
    };
    if !pack
        .children
        .first()
        .is_some_and(|c| c.width > 0 && c.height > 0)
    {
        return false;
    }
    sprites.blit_region(screen, &pack, 0, rect, false);
    true
}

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

fn disc(screen: &mut Screen, cx: i32, cy: i32, radius: i32, color: u32) {
    for y in -radius..=radius {
        let half = ((radius * radius - y * y) as f32).sqrt() as i32;
        screen.fill_rect(cx - half, cy + y, 2 * half + 1, 1, color);
    }
}

pub(crate) fn draw_map_frame(
    sprites: &mut SpriteCache,
    screen: &mut Screen,
    (map_x, map_y): (i32, i32),
    fixed_compass: Option<[i32; 4]>,
) {
    let [cx, cy, cw, ch] = fixed_compass.unwrap_or([map_x - 5, 5, 33, 33]);
    if !sprites.draw_named(screen, "map_ring", 0, map_x - 5, map_y - 5) && fixed_compass.is_some() {
        // The native fallback has no map mask. Add a rim around its circular
        // tile projection so the boundary stays legible on the stone panel.
        for y in -76i32..=76 {
            for x in -76i32..=76 {
                let r = x * x + y * y;
                if (73 * 73..=76 * 76).contains(&r) {
                    screen.px(
                        map_x + 76 + x,
                        map_y + 76 + y,
                        if r < 75 * 75 {
                            pack(154, 126, 77)
                        } else {
                            BLACK
                        },
                    );
                }
            }
        }
    }
    sprites.draw_named(screen, "compass_ring", 0, cx - 5, cy - 5);
    let (Some(compass), Some(mask)) = (sprites.pack_named("compass"), sprites.pack(1186)) else {
        if fixed_compass.is_some() {
            let (x, y) = (cx + cw / 2, cy + ch / 2);
            disc(screen, x, y, 16, BLACK);
            disc(screen, x, y, 15, pack(154, 126, 77));
            disc(screen, x, y, 13, pack(47, 40, 30));
            screen.line(x - 10, y, x + 10, y, pack(122, 94, 57));
            screen.line(x - 4, y + 1, x, y - 10, WHITE);
            screen.line(x + 4, y + 1, x, y - 10, WHITE);
            screen.line(x - 4, y + 1, x, y + 10, pack(170, 48, 28));
            screen.line(x + 4, y + 1, x, y + 10, pack(170, 48, 28));
        }
        return;
    };
    let Some(shape) = mask.children.first() else {
        return;
    };
    // The map is currently north-up, so use the original compass at angle 0.
    // Sprite 1186 is a stencil, not the artwork to draw in the empty ring.
    let (mx, my) = (cx, cy);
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
    [x, y, w, h]: [i32; 4],
    value: u8,
    percent: u8,
    enabled: bool,
) {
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
    if !shown {
        let (label, fill) = match orb {
            Orb::Health => ("HP", pack(145, 34, 28)),
            Orb::Prayer => ("Pr", pack(24, 98, 112)),
            Orb::Run => (
                "Run",
                if enabled {
                    pack(38, 120, 52)
                } else {
                    pack(125, 81, 21)
                },
            ),
            Orb::Summoning => ("Su", pack(86, 56, 111)),
        };
        let (cx, cy) = (x + 16, y + h / 2);
        screen.fill_rect(cx, cy - 10, w - 16, 21, pack(30, 24, 18));
        screen.rect_outline(cx, cy - 10, w - 16, 21, pack(135, 111, 79));
        disc(screen, cx, cy, 16, BLACK);
        disc(screen, cx, cy, 15, pack(177, 141, 88));
        disc(screen, cx, cy, 13, pack(50, 39, 29));
        disc(screen, cx, cy, 12, fill);
        draw_centered(screen, font, cx, cy - 6, 10, WHITE, label);
    }
    let text = value.to_string();
    let center = x + if shown { 42 } else { 44 };
    let top = y + if shown { 15 } else { 10 };
    let color = value_color(percent);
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
    fn chatbox_fallback_fits_above_gameplay_tabs_at_small_and_large_sizes() {
        for (width, height) in [(640, 480), (1024, 768)] {
            let mut sprites = SpriteCache::default();
            let mut screen = Screen::new(width as usize, height as usize);
            let mut font = Font::embedded();
            let rect @ [x, y, w, h] = chatbox_rect(width, height, 36);
            draw_chatbox(&mut sprites, &mut screen, &mut font, rect, None);
            assert_eq!(y + h, height - 36);
            assert!(x + w < width - 200, "leaves room for the sidebar");
            assert_ne!(screen.buf[(y as usize + 10) * screen.width + 10], 0);
            for (index, &pixel) in screen.buf.iter().enumerate() {
                if pixel != 0 {
                    let (px, py) = ((index % screen.width) as i32, (index / screen.width) as i32);
                    assert!((x..x + w).contains(&px) && (y..y + h).contains(&py));
                }
            }
        }
    }

    #[test]
    #[ignore = "requires the user's revision-530 cache in RS2009_CACHE"]
    fn real_chat_art_paints_the_paper_and_footer_at_both_sizes() {
        let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let mut sprites = SpriteCache::new(Some(std::path::Path::new(&dir)));
        for (group, width, height) in [
            (1017, 519, 142),
            (1018, 519, 23),
            (1019, 56, 22),
            (1024, 111, 22),
        ] {
            let pack = sprites.pack(group).expect("real chat sprite");
            assert_eq!((pack.max_width, pack.max_height), (width, height));
        }
        let mut font = Font::embedded();
        for (width, height) in [(640, 480), (1024, 768)] {
            let mut screen = Screen::new(width as usize, height as usize);
            let rect @ [_, y, w, _] = chatbox_rect(width, height, 36);
            draw_chatbox(&mut sprites, &mut screen, &mut font, rect, None);
            let mut paper_colors = std::collections::HashSet::new();
            for py in y + 10..y + 100 {
                for px in 10..w - 10 {
                    paper_colors.insert(screen.buf[py as usize * screen.width + px as usize]);
                }
            }
            assert!(
                paper_colors.len() > 30,
                "the cached paper texture is present"
            );
            assert_ne!(screen.buf[(y as usize + 150) * screen.width + 2], 0);
        }
    }

    #[test]
    fn orb_positions_anchor_to_the_right_and_low_values_turn_red() {
        assert_eq!(Orb::Run.bounds(765), [565, 107, 57, 34]);
        assert_eq!(Orb::Run.bounds(1024), [824, 107, 57, 34]);
        assert_eq!(value_color(0), 0xffff0000);
        assert_eq!(value_color(50), 0xffffff00);
        assert_eq!(value_color(100), 0xff00ff00);
    }
}
