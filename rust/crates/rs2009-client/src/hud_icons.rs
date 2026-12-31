//! Cache-backed artwork shared by fixed (548) and resizable (746) frames.

use crate::app::{draw_centered, draw_stone_panel};
use crate::game::chat::{ChatHistory, ChatMode};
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
    chat: &mut ChatHistory,
    mouse: (f32, f32),
    private_mode: u8,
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

    let hovered = (0..8).find(|&i| crate::app::hit_rect(channel_rect(rect, i), mouse));
    chat.hover(hovered.filter(|&i| i < 7));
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
        let button @ [bx, by, bw, _] = channel_rect(rect, i);
        let art = chat.button_sprite(i, hovered == Some(i));
        if !draw_chat_art(sprites, screen, art, button) {
            draw_chat_button_fallback(screen, button, art);
        }
        if (2..=6).contains(&i) {
            draw_chat_label(sprites, screen, font, [bx, by, bw, 11], label, WHITE, true);
            let mode = channel_mode(i, private_mode);
            let (text, color) = mode
                .map(ChatMode::label)
                .unwrap_or(("N/A", pack(180, 174, 159)));
            draw_chat_label(
                sprites,
                screen,
                font,
                [bx, by + 11, bw, 11],
                text,
                color,
                false,
            );
        } else {
            draw_chat_label(sprites, screen, font, button, label, WHITE, true);
        }
    }
}

// Public, Clan and Trade have no delivery filter in the native transport.
// Assist has no service. These read-only labels describe those capabilities.
// Private is the only server-synchronized delivery setting.
fn channel_mode(index: usize, private_mode: u8) -> Option<ChatMode> {
    match index {
        2 | 4 | 5 => Some(ChatMode::On),
        3 if private_mode < 3 => ChatMode::from_value(private_mode),
        6 => Some(ChatMode::Off),
        _ => None,
    }
}

fn draw_chat_button_fallback(screen: &mut Screen, [x, y, w, h]: [i32; 4], art: u16) {
    let color = match art {
        1020 | 1025 => pack(89, 77, 54),
        1021 => pack(45, 79, 118),
        1022 => pack(119, 90, 44),
        1023 => pack(149, 118, 65),
        _ => pack(48, 40, 28),
    };
    screen.fill_rect(x, y, w, h, color);
    screen.rect_outline(x, y, w, h, pack(177, 141, 88));
}

fn draw_chat_label(
    sprites: &mut SpriteCache,
    screen: &mut Screen,
    font: &mut Font,
    rect @ [x, y, w, h]: [i32; 4],
    text: &str,
    color: u32,
    centered_vertically: bool,
) {
    if !sprites.draw_hud_text(screen, rect, text, color, centered_vertically) {
        let text = font.fit_prefix(10, false, text, (w - 4).max(0));
        draw_centered(
            screen,
            font,
            x + w / 2,
            y + if centered_vertically { (h - 10) / 2 } else { 0 },
            10,
            color,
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
    fn value_center(self) -> i32 {
        // Interfaces 747–749 use x=31, width=24. Interface 750 uses x=29.
        if self == Self::Run {
            41
        } else {
            43
        }
    }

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

/// Live skill packets carry remaining points and cumulative XP separately.
/// Boosts can exceed the permanent level, while the meter stays full.
pub(crate) fn resource_percent(current: u8, xp: i32) -> u8 {
    ((u32::from(current) * 100 / u32::from(resource_base_level(xp))).min(100)) as u8
}

fn resource_base_level(xp: i32) -> u8 {
    static THRESHOLDS: std::sync::OnceLock<[u32; 99]> = std::sync::OnceLock::new();
    let thresholds = THRESHOLDS
        .get_or_init(|| std::array::from_fn(|i| crate::skills::xp_for_level(i as u8 + 1)));
    thresholds
        .partition_point(|&minimum| minimum <= xp.max(0) as u32)
        .max(1) as u8
}

/// Script 817 computes this directly from points, before rounding a percentage.
pub(crate) fn resource_fill_height(current: u8, xp: i32) -> u8 {
    ((u32::from(current) * 31 / u32::from(resource_base_level(xp))).min(31)) as u8
}

fn draw_fill(
    screen: &mut Screen,
    fill: &rs2009_protocol::cache::SpritePack,
    empty: &rs2009_protocol::cache::SpritePack,
    x: i32,
    y: i32,
    filled_height: u8,
) -> bool {
    if [fill, empty].iter().any(|pack| {
        !pack
            .children
            .first()
            .is_some_and(|child| child.width > 0 && child.height > 0)
    }) {
        return false;
    }
    // Interfaces 747–749 draw the full colored sprite and cover its top with
    // the textured empty sprite. Script 817 resizes that tiled overlay on its
    // 31px canvas, retaining each child's authored transparent padding.
    SpriteCache::draw(screen, fill, 0, x, y);
    let bottom = y + 31 - i32::from(filled_height.min(31));
    SpriteCache::draw_where(screen, empty, 0, x, y, |_, py| py < bottom);
    true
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
    filled_height: u8,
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
        let fill = sprites.pack(orb_fill);
        let empty = sprites.pack(1245);
        sprites.draw_pack(screen, 1206, 0, x, y)
            && fill.zip(empty).is_some_and(|(fill, empty)| {
                draw_fill(screen, &fill, &empty, x + 1, y + 1, filled_height)
            })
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
        let top = cy + 12 - 24 * i32::from(percent.min(100)) / 100;
        for dy in -12i32..=12 {
            if cy + dy >= top && percent > 0 {
                let half = ((144 - dy * dy) as f32).sqrt() as i32;
                screen.fill_rect(cx - half, cy + dy, half * 2 + 1, 1, fill);
            }
        }
        draw_centered(screen, font, cx, cy - 6, 10, WHITE, label);
    }
    let text = value.to_string();
    let center = x + if shown { orb.value_center() } else { 44 };
    let top = y + if shown { 15 } else { 10 };
    let color = value_color(percent);
    if shown
        && sprites.draw_hud_number(
            screen,
            [x + orb.value_center() - 12, y + 15, 24, 14],
            value,
            color,
        )
    {
        return;
    }
    draw_centered(screen, font, center + 1, top + 1, 12, BLACK, &text);
    draw_centered(screen, font, center, top, 12, color, &text);
}

fn value_color(percent: u8) -> u32 {
    // Stat script 805 and run-energy script 806 use the same four bands.
    match percent {
        0..=25 => pack(255, 0, 0),
        26..=50 => pack(255, 152, 31),
        51..=75 => pack(255, 255, 0),
        _ => pack(0, 255, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_meter_uses_permanent_level_and_caps_boosts() {
        let xp = crate::skills::xp_for_level(50) as i32;
        assert_eq!(resource_percent(50, xp), 100);
        assert_eq!(resource_percent(25, xp), 50);
        assert_eq!(resource_percent(0, xp), 0);
        assert_eq!(resource_percent(51, xp), 100);
        assert_eq!(resource_percent(1, -1), 100);
        assert_eq!(resource_percent(99, i32::MAX), 100);
    }

    #[test]
    fn authored_fill_uses_the_textured_empty_overlay_and_canvas_padding() {
        use rs2009_protocol::cache::{SpriteChild, SpritePack};
        let fill = SpritePack {
            max_width: 31,
            max_height: 31,
            palette: vec![0, 0x00ff0000],
            children: vec![SpriteChild {
                offset_x: 2,
                offset_y: 2,
                width: 3,
                height: 27,
                pixels: [0, 1, 1].repeat(27),
                alpha: None,
            }],
        };
        let mut empty = fill.clone();
        empty.palette[1] = 0x000000ff;
        let background = pack(17, 31, 47);
        for filled in [0, 1, 15, 30, 31, 255] {
            let mut screen = Screen::new(40, 40);
            screen.buf.fill(background);
            assert!(draw_fill(&mut screen, &fill, &empty, 3, 4, filled));
            for row in 0..31 {
                assert_eq!(screen.buf[(4 + row) * screen.width + 5], background);
                let expected = if !(2..29).contains(&row) {
                    background
                } else if row < 31 - usize::from(filled.min(31)) {
                    pack(0, 0, 255)
                } else {
                    pack(255, 0, 0)
                };
                assert_eq!(screen.buf[(4 + row) * screen.width + 6], expected);
            }
        }
    }

    #[test]
    fn fill_height_is_rounded_directly_from_the_current_and_base_levels() {
        for base in 1..=99 {
            let xp = crate::skills::xp_for_level(base) as i32;
            for current in 0..=255 {
                assert_eq!(
                    resource_fill_height(current, xp),
                    (31 * u32::from(current) / u32::from(base)).min(31) as u8
                );
            }
        }
        let xp = crate::skills::xp_for_level(6) as i32;
        assert_eq!(resource_percent(1, xp), 16);
        assert_eq!(resource_fill_height(1, xp), 5);
        assert_eq!(31 * u16::from(resource_percent(1, xp)) / 100, 4);
    }

    #[test]
    fn fallback_orb_retains_its_ring_and_drains_from_the_top() {
        let mut sprites = SpriteCache::default();
        let mut font = Font::embedded();
        let mut images = Vec::new();
        for percent in [0, 50, 100] {
            let mut screen = Screen::new(80, 50);
            draw_orb(
                &mut sprites,
                &mut screen,
                &mut font,
                Orb::Health,
                [5, 5, 57, 34],
                5,
                percent,
                (31 * u16::from(percent) / 100) as u8,
                false,
            );
            images.push(screen);
        }
        let sample = |image: &Screen, x: usize, y: usize| image.buf[y * image.width + x];
        let (x, y) = (11, 17);
        assert_eq!(sample(&images[0], x, y), sample(&images[1], x, y));
        assert_ne!(sample(&images[1], x, y), sample(&images[2], x, y));
        assert_ne!(sample(&images[0], x, y + 10), sample(&images[1], x, y + 10));
        assert_eq!(sample(&images[1], x, y + 10), sample(&images[2], x, y + 10));
        for image in &images {
            assert_eq!(sample(image, 6, 22), pack(177, 141, 88));
        }
    }

    #[test]
    fn footer_modes_describe_native_delivery_and_assist_availability() {
        for private_mode in 0..=u8::MAX {
            for index in [2, 4, 5] {
                assert_eq!(channel_mode(index, private_mode), Some(ChatMode::On));
            }
            assert_eq!(channel_mode(6, private_mode), Some(ChatMode::Off));
            assert_eq!(
                channel_mode(3, private_mode),
                match private_mode {
                    0 => Some(ChatMode::On),
                    1 => Some(ChatMode::Friends),
                    2 => Some(ChatMode::Off),
                    _ => None,
                }
            );
        }
        for index in [0, 1, 7, 8] {
            assert_eq!(channel_mode(index, 0), None);
        }
    }

    #[test]
    fn footer_hitboxes_match_interface_751_and_share_its_scaling() {
        let rect = [0, 0, 519, 165];
        for (index, left) in [5, 62, 119, 176, 233, 290, 347, 404]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                channel_rect(rect, index),
                [left, 143, if index == 7 { 111 } else { 56 }, 22]
            );
        }
        for width in [428, 519] {
            let rect = [7, 15, width, 165];
            let mut previous_right = 7;
            for index in 0..8 {
                let [x, y, w, h] = channel_rect(rect, index);
                assert!(x >= previous_right && x + w <= 7 + width);
                assert_eq!((y, h), (158, 22));
                previous_right = x + w;
            }
        }
    }

    #[test]
    fn missing_footer_sprites_preserve_selected_hovered_and_unread_states() {
        let mut colors = std::collections::HashSet::new();
        for art in 1019..=1023 {
            let mut screen = Screen::new(60, 26);
            draw_chat_button_fallback(&mut screen, [2, 2, 56, 22], art);
            assert!(colors.insert(screen.buf[3 * screen.width + 3]));
            assert_eq!(screen.buf[2 * screen.width + 2], pack(177, 141, 88));
            assert_eq!(screen.buf[0], 0);
        }
        for (normal, hovered) in [(1019, 1020), (1024, 1025)] {
            let mut screen = Screen::new(60, 26);
            draw_chat_button_fallback(&mut screen, [2, 2, 56, 22], normal);
            let before = screen.buf.clone();
            draw_chat_button_fallback(&mut screen, [2, 2, 56, 22], hovered);
            assert_ne!(screen.buf, before);
        }
    }

    #[test]
    fn chatbox_fallback_fits_above_gameplay_tabs_at_small_and_large_sizes() {
        for (width, height) in [(640, 480), (1024, 768)] {
            let mut sprites = SpriteCache::default();
            let mut screen = Screen::new(width as usize, height as usize);
            let mut font = Font::embedded();
            let rect @ [x, y, w, h] = chatbox_rect(width, height, 36);
            draw_chatbox(
                &mut sprites,
                &mut screen,
                &mut font,
                rect,
                &mut ChatHistory::default(),
                (-1., -1.),
                0,
            );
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
            (1020, 56, 22),
            (1021, 56, 22),
            (1022, 56, 22),
            (1023, 56, 22),
            (1024, 111, 22),
            (1025, 111, 22),
        ] {
            let pack = sprites.pack(group).expect("real chat sprite");
            assert_eq!((pack.max_width, pack.max_height), (width, height));
        }
        let mut font = Font::embedded();
        for (width, height) in [(640, 480), (1024, 768)] {
            let mut screen = Screen::new(width as usize, height as usize);
            let rect @ [_, y, w, _] = chatbox_rect(width, height, 36);
            draw_chatbox(
                &mut sprites,
                &mut screen,
                &mut font,
                rect,
                &mut ChatHistory::default(),
                (-1., -1.),
                0,
            );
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
    #[ignore = "requires the user's revision-530 cache in RS2009_CACHE"]
    fn real_orb_fills_match_the_original_canvas_overlay() {
        let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let mut sprites = SpriteCache::new(Some(std::path::Path::new(&dir)));
        let background = pack(17, 31, 47);
        let empty = sprites.pack(1245).expect("real empty orb overlay");
        assert_eq!((empty.max_width, empty.max_height), (31, 31));
        let mask = &empty.children[0];
        assert_eq!(
            (mask.offset_x, mask.offset_y, mask.width, mask.height),
            (2, 2, 27, 27)
        );
        for group in [1208, 1209, 1244] {
            let fill = sprites.pack(group).expect("real orb fill");
            assert_eq!((fill.max_width, fill.max_height), (31, 31));
            let child = &fill.children[0];
            assert_eq!(
                (child.offset_x, child.offset_y, child.width, child.height),
                (2, 2, 27, 27)
            );
            for filled in 0..=31 {
                let mut screen = Screen::new(40, 40);
                screen.buf.fill(background);
                assert!(draw_fill(&mut screen, &fill, &empty, 3, 4, filled));
                let mut expected = vec![background; 40 * 40];
                // Interface 747/748/749 layer the colored child, then the empty
                // graphic tiled inside the top (31 - filled) rows of its canvas.
                for (pack, overlay) in [(&*fill, false), (&*empty, true)] {
                    let c = &pack.children[0];
                    assert!(c.alpha.is_none());
                    for sy in 0..usize::from(c.height) {
                        for sx in 0..usize::from(c.width) {
                            let canvas_y = usize::from(c.offset_y) + sy;
                            if overlay && canvas_y >= 31 - usize::from(filled) {
                                continue;
                            }
                            let index = c.pixels[sy * usize::from(c.width) + sx];
                            if index != 0 {
                                let px = 3 + usize::from(c.offset_x) + sx;
                                let py = 4 + canvas_y;
                                expected[py * 40 + px] =
                                    pack.palette[usize::from(index)] | 0xff000000;
                            }
                        }
                    }
                }
                assert_eq!(screen.buf, expected, "group {group}, filled {filled}");
            }
        }
        for group in [423, 1206, 1457] {
            let sprite = sprites.pack(group).expect("real orb ring or run button");
            assert_eq!((sprite.max_width, sprite.max_height), (57, 34));
        }
        for group in [1197, 1198, 1200] {
            let sprite = sprites.pack(group).expect("real orb icon");
            assert_eq!((sprite.max_width, sprite.max_height), (20, 20));
        }
    }

    #[test]
    fn orb_positions_anchor_to_the_right_and_low_values_turn_red() {
        assert_eq!(Orb::Health.value_center(), 43);
        assert_eq!(Orb::Prayer.value_center(), 43);
        assert_eq!(Orb::Summoning.value_center(), 43);
        assert_eq!(Orb::Run.value_center(), 41);
        assert_eq!(Orb::Run.bounds(765), [565, 107, 57, 34]);
        assert_eq!(Orb::Run.bounds(1024), [824, 107, 57, 34]);
        assert_eq!(value_color(0), 0xffff0000);
        assert_eq!(value_color(25), 0xffff0000);
        assert_eq!(value_color(26), 0xffff981f);
        assert_eq!(value_color(50), 0xffff981f);
        assert_eq!(value_color(51), 0xffffff00);
        assert_eq!(value_color(75), 0xffffff00);
        assert_eq!(value_color(76), 0xff00ff00);
        assert_eq!(value_color(100), 0xff00ff00);
    }
}
