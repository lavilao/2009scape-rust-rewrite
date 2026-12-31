//! Interface 548 has a fixed 765 by 503 canvas. Keep one resolved layout
//! for rendering and input, even when a cache supplies only some widgets.
use super::{GameState, Orb, PackLayout, MINIMAP_SIZE};
use crate::{
    app::{draw_stone_panel, hit_rect},
    hud_icons,
    render::{pack, Screen},
    sprites::{SpriteCache, HUD_TABS},
};
use rs2009_protocol::interfaces::InterfaceDef;

type Rect = [i32; 4];
const CANVAS: Rect = [0, 0, 765, 503];
const SIDEBAR: Rect = [516, 0, 249, 503];
const VIEWPORT: Rect = [4, 4, 512, 334];

pub(super) struct Frame {
    tabs: [Rect; 14],
    icons: [Option<(i32, i32)>; 14],
    orbs: [Rect; 4],
    map_button: Rect,
    pub(super) map_art: Option<u16>,
    chat: Rect,
    side: Rect,
    pub(super) compass: Rect,
    map: (i32, i32),
    backgrounds: Vec<(u16, Rect)>,
}

// IF3 positions use a 14-bit fraction of the available extent for modes 3–5.
fn axis(origin: i32, extent: i32, pos: i16, size: u16, align: i8, sizing: i8) -> (i32, i32) {
    let size = i32::from(size);
    let length = match sizing {
        1 => extent - size,
        2 => (extent * size) >> 14,
        _ => size,
    };
    let pos = i32::from(pos);
    let offset = if align >= 3 {
        (pos * extent) >> 14
    } else {
        pos
    };
    let start = match align {
        1 | 4 => (extent - length) / 2 + offset,
        2 | 5 => extent - length - offset,
        _ => offset,
    };
    (origin + start, length)
}
fn resolve(group: &[Option<InterfaceDef>], def: &InterfaceDef, depth: u8) -> Option<Rect> {
    if depth > 16 || def.hidden {
        return None;
    }
    let [x, y, w, h] = if def.parent_id < 0 {
        CANVAS
    } else {
        let parent = group.get((def.parent_id & 0xffff) as usize)?.as_ref()?;
        resolve(group, parent, depth + 1)?
    };
    let (x, w) = axis(
        x,
        w,
        def.original_x,
        def.original_width,
        def.x_mode,
        def.width_mode,
    );
    let (y, h) = axis(
        y,
        h,
        def.original_y,
        def.original_height,
        def.y_mode,
        def.height_mode,
    );
    ((1..=765).contains(&w) && (1..=503).contains(&h)).then_some([x, y, w, h])
}
impl Frame {
    pub(super) fn new(group: &[Option<InterfaceDef>]) -> Self {
        let mut frame = Self {
            // Interface 548 positions on a 765x503 canvas. The outer tab
            // stones are five pixels wider than the middle stones.
            tabs: std::array::from_fn(|i| {
                let col = i % 7;
                let x = [522, 560, 593, 626, 659, 692, 725][col];
                [
                    x,
                    if i < 7 { 168 } else { 466 },
                    if col == 0 || col == 6 { 38 } else { 33 },
                    36,
                ]
            }),
            icons: [None; 14],
            orbs: [
                [690, 11, 57, 34],
                [706, 50, 57, 34],
                [706, 89, 57, 34],
                [690, 127, 57, 34],
            ],
            map_button: [526, 124, 34, 34],
            map_art: None,
            side: [543, 210, 198, 250],
            chat: [0, 338, 519, 165],
            compass: [527, 8, 33, 33],
            map: (551, 9),
            backgrounds: Vec::new(),
        };
        let mut buttons = [false; 14];
        for def in group.iter().flatten() {
            let Some(rect @ [x, y, w, h]) = resolve(group, def, 0) else {
                continue;
            };
            // 548:75 hosts the chat paper (752) and 548:86 the inventory
            // (149). Both are mounted by the server at login.
            if def.child() == 75 && w == 519 && (330..=338).contains(&y) {
                frame.chat = [x, y, 519, 165];
            }
            if def.child() == 86 && x >= 519 && w >= 180 && h >= 245 {
                frame.side[0] = (x + (w - 198) / 2).clamp(519, 567);
                frame.side[1] = (y + (h - 250) / 2).clamp(204, 217);
            }
            // Some bottom-row icon canvases extend a pixel or two beyond
            // their parent. Honor the icon offset and let the blitter clip.
            let bottom_icon = (27..=33).contains(&def.child()) && w == 32 && h == 36 && y < 503;
            if x < 0 || y < 0 || x + w > 765 || (y + h > 503 && !bottom_icon) {
                continue;
            }
            if x < SIDEBAR[0] {
                // Only the two viewport trim strips belong over the world.
                if matches!(def.child(), 53 | 59) && def.kind == 5 && def.sprite_id > 0 {
                    if let Ok(id) = u16::try_from(def.sprite_id) {
                        frame.backgrounds.push((id, rect));
                    }
                }
                continue;
            }
            match def.content_type {
                1338 => {
                    frame.map = (x + (w - MINIMAP_SIZE) / 2, y + (h - MINIMAP_SIZE) / 2);
                    continue;
                }
                1339 => {
                    frame.compass = rect;
                    continue;
                }
                _ => (),
            }
            // InterfaceManager mounts HP, prayer, run and summoning on
            // 70..73. A missing widget must not shift the other orbs.
            if def.kind == 0 && (70..=73).contains(&def.child()) && w == 57 && h == 34 && y < 168 {
                frame.orbs[(def.child() - 70) as usize] = rect;
            }
            if def.kind == 5 && def.child() == 66 && w == 34 && h == 34 {
                frame.map_button = rect;
                frame.map_art = u16::try_from(def.sprite_id).ok().filter(|id| *id > 0);
                continue;
            }
            // A button and its overlaid icon can have different offsets.
            // Use the button as the hit target even for an unavailable sprite.
            if def.kind == 5 && (33..=38).contains(&w) && h == 36 {
                let index = match def.child() {
                    38..=44 => Some(def.child() - 38),
                    20..=26 => Some(def.child() - 20 + 7),
                    _ => None,
                };
                if let Some(i) = index {
                    frame.tabs[i as usize] = rect;
                    buttons[i as usize] = true;
                    continue;
                }
            }
            if def.kind != 5 || def.sprite_id <= 0 {
                continue;
            }
            let Ok(sprite) = u16::try_from(def.sprite_id) else {
                continue;
            };
            if let Some(&(_, id, _)) = HUD_TABS.iter().find(|&&(_, _, icon)| icon == sprite) {
                let index = usize::from(id - 41);
                frame.icons[index] = Some((x, y));
                if !buttons[index] && w == 33 && h == 36 {
                    frame.tabs[index] = rect;
                }
            } else if !matches!(sprite, 1030 | 1186) && (w > 36 || h > 36) {
                frame.backgrounds.push((sprite, rect));
            }
        }
        // The Friends overlay in rev 530 extends five pixels under Ignore.
        // Resolve overlaps in paint order so the frontmost button gets input.
        for row in frame.tabs.chunks_exact_mut(7) {
            for i in 0..6 {
                let gap = row[i + 1][0] - row[i][0];
                if gap > 0 {
                    row[i][2] = row[i][2].min(gap);
                }
            }
        }
        frame
    }
    pub(super) fn icon_origin(&self, id: u8) -> (i32, i32) {
        let i = usize::from(id - 41);
        let [x, y, w, _] = self.tabs[i];
        self.icons[i].unwrap_or((x + (w - 32) / 2, y))
    }
    pub(super) fn draw(&self, sprites: &mut SpriteCache, screen: &mut Screen) {
        screen.fill_rect(0, 0, 516, 4, pack(27, 22, 17));
        screen.fill_rect(0, 4, 4, 334, pack(27, 22, 17));
        draw_stone_panel(screen, SIDEBAR);
        sprites.tile_named(screen, "tradebacking", 0, [524, 5, 236, 493]);
        for &(id, [x, y, _, _]) in &self.backgrounds {
            sprites.draw_pack(screen, id, 0, x, y);
        }
        if self.backgrounds.is_empty() {
            sprites.draw_named(screen, "mapback", 0, 516, 4);
        }
        screen.fill_rect(518, 0, 1, 338, pack(27, 22, 17));
    }
}

impl GameState {
    pub(super) fn tab_rect(&self, w: i32, h: i32, index: usize, id: u8) -> Rect {
        if self.options.fixed {
            return self.fixed_frame.tabs[usize::from(id - 41)];
        }
        let [x, y, _, h] = Self::tab_strip_rect(w, h);
        [x + index as i32 * Self::TAB_W, y, Self::TAB_W, h]
    }
    pub(super) fn side_panel_rect(&self, w: i32, h: i32) -> Rect {
        if self.options.fixed {
            self.fixed_frame.side
        } else {
            Self::extra_tab_rect(w, h)
        }
    }
    pub(super) fn pack_layout(&self, w: i32, h: i32) -> PackLayout {
        if self.options.fixed {
            let [x, y, width, _] = self.fixed_frame.side;
            PackLayout {
                x,
                y,
                width,
                cell_h: 24,
            }
        } else {
            PackLayout::new(w, h)
        }
    }
    pub(super) fn chat_rect(&self, w: i32, h: i32) -> Rect {
        if self.options.fixed {
            self.fixed_frame.chat
        } else {
            hud_icons::chatbox_rect(w, h, Self::TAB_STRIP_H)
        }
    }
    pub(crate) fn hud_contains(&self, w: i32, h: i32, mouse: (f32, f32)) -> bool {
        hit_rect(self.chat_rect(w, h), mouse)
            || (self.options.fixed && hit_rect(CANVAS, mouse) && !hit_rect(VIEWPORT, mouse))
    }
    pub(super) fn map_origin(&self, w: i32) -> (i32, i32) {
        if self.options.fixed {
            self.fixed_frame.map
        } else {
            Self::minimap_origin(w)
        }
    }
    pub(crate) fn map_button_rect(&self, width: i32) -> [i32; 4] {
        if self.options.fixed {
            self.fixed_frame.map_button
        } else {
            [width - 37, 136, 33, 27]
        }
    }
    pub(crate) fn orb_rect(&self, orb: Orb, w: i32) -> Rect {
        if self.options.fixed {
            self.fixed_frame.orbs[orb as usize]
        } else {
            orb.bounds(w)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{Command, InvItemView},
        render::{Font, WHITE},
    };

    fn game() -> GameState {
        let mut game = GameState::new(None, "Test".into(), "tester".into());
        game.options.fixed = true;
        game
    }
    #[test]
    fn fixed_hud_uses_548_nested_anchors_and_ignores_hidden_and_cyclic_widgets() {
        let parent = InterfaceDef {
            id: 548 << 16,
            parent_id: -1,
            original_width: 246,
            original_height: 503,
            x_mode: 2,
            ..Default::default()
        };
        let child = InterfaceDef {
            id: parent.id + 1,
            parent_id: parent.id,
            kind: 5,
            sprite_id: 900,
            original_width: 33,
            original_height: 36,
            original_x: 98,
            original_y: 167,
            ..Default::default()
        };
        let compass = InterfaceDef {
            id: parent.id + 2,
            content_type: 1339,
            original_x: 18,
            original_y: 7,
            ..child.clone()
        };
        let map = InterfaceDef {
            id: parent.id + 3,
            content_type: 1338,
            original_width: 152,
            original_height: 152,
            original_x: 61,
            original_y: 8,
            ..child.clone()
        };
        let hidden = InterfaceDef {
            hidden: true,
            original_x: 2,
            ..child.clone()
        };
        let cyclic = InterfaceDef {
            parent_id: parent.id + 5,
            original_x: 3,
            ..child.clone()
        };
        let f = Frame::new(&[parent, child, compass, map, hidden, cyclic].map(Some));
        assert_eq!(f.tabs[3], [617, 167, 33, 36]);
        assert_eq!(f.compass, [537, 7, 33, 36]);
        assert_eq!(f.map, (580, 8));
    }
    #[test]
    fn fixed_hud_530_controls_use_button_geometry_instead_of_icon_bounds() {
        let mut group = vec![None; 76];
        let widget = |index, parent, x, y, width, height, sprite| InterfaceDef {
            id: (548 << 16) | index,
            parent_id: if parent == -1 {
                -1
            } else {
                (548 << 16) | parent
            },
            original_x: x,
            original_y: y,
            original_width: width,
            original_height: height,
            kind: if sprite > 0 { 5 } else { 0 },
            sprite_id: sprite,
            ..Default::default()
        };
        group[12] = Some(widget(12, -1, 516, 0, 249, 168, 0));
        group[66] = Some(widget(66, 12, 10, 124, 34, 34, 1408));
        group[70] = Some(widget(70, 12, 174, 11, 57, 34, 0));
        // Missing neighbours must not affect an independently moved run orb.
        group[72] = Some(widget(72, 12, 188, 89, 57, 34, 0));
        group[16] = Some(widget(16, -1, 519, 466, 246, 37, 0));
        group[18] = Some(widget(18, 16, 0, 0, 269, 37, 0));
        group[21] = Some(widget(21, 18, 41, 0, 38, 36, 1030));
        group[22] = Some(widget(22, 18, 74, 0, 33, 36, 1030));
        group[28] = Some(widget(28, 18, 42, 2, 32, 36, 904));
        group[33] = Some(widget(33, 18, 208, 3, 32, 36, 909));
        let mut g = game();
        g.fixed_frame = Frame::new(&group);
        assert_eq!(g.fixed_frame.icon_origin(49), (561, 468));
        assert_eq!(g.fixed_frame.icon_origin(54), (727, 469));
        assert_eq!(g.tab_hit(765, 503, 560., 466.), Some("Friends"));
        assert_eq!(g.tab_hit(765, 503, 592., 501.), Some("Friends"));
        assert_eq!(g.tab_hit(765, 503, 593., 466.), Some("Ignore"));
        assert_eq!(g.fixed_frame.map_art, Some(1408));
        assert_eq!(g.map_button_rect(765), [526, 124, 34, 34]);
        assert_eq!(g.orb_rect(Orb::Run, 765), [704, 89, 57, 34]);
        assert!(g.status_orb_hit(765, (738., 21.)));
        assert!(!g.atlas_press(765, 503, (738., 21.), true));
        assert!(g.atlas_press(765, 503, (543., 141.), true));
    }

    #[test]
    fn fixed_hud_fallback_matches_530_viewport_and_minimap_controls() {
        let g = game();
        assert_eq!(g.map_origin(765), (551, 9));
        assert_eq!(g.fixed_frame.compass, [527, 8, 33, 33]);
        assert_eq!(g.map_button_rect(765), [526, 124, 34, 34]);
        assert_eq!(g.orb_rect(Orb::Health, 765), [690, 11, 57, 34]);
        assert_eq!(g.orb_rect(Orb::Prayer, 765), [706, 50, 57, 34]);
        assert_eq!(g.orb_rect(Orb::Run, 765), [706, 89, 57, 34]);
        assert_eq!(g.orb_rect(Orb::Summoning, 765), [690, 127, 57, 34]);
        assert_eq!(
            hud_icons::chat_content_rect(g.chat_rect(765, 503)),
            [6, 345, 507, 130]
        );
        for point in [(3., 4.), (4., 3.), (516., 337.), (515., 338.)] {
            assert!(g.hud_contains(765, 503, point));
        }
        for point in [(4., 4.), (515., 337.)] {
            assert!(!g.hud_contains(765, 503, point));
        }
        for (x, y, name) in [
            (522., 168., "Combat"),
            (559., 203., "Combat"),
            (560., 168., "Skills"),
            (762., 203., "Magic"),
            (522., 466., "Follower"),
            (762., 501., "Music"),
        ] {
            assert_eq!(g.tab_hit(765, 503, x, y), Some(name));
        }
    }

    #[test]
    fn fixed_hud_fallback_routes_both_tab_rows_chat_and_the_last_inventory_cell() {
        let mut g = game();
        assert_eq!(g.chat_rect(765, 503), [0, 338, 519, 165]);
        assert!(g.hud_contains(765, 503, (518., 502.)));
        assert!(g.hud_contains(765, 503, (763., 300.)));
        assert!(!g.hud_contains(765, 503, (300., 337.)));
        let layout = g.pack_layout(765, 503);
        for (i, &(name, id, _)) in HUD_TABS.iter().enumerate() {
            let [x, y, w, h] = g.tab_rect(765, 503, i, id);
            assert!(if id < 48 {
                y + h <= layout.y
            } else {
                y >= layout.y + layout.height()
            });
            assert_eq!(
                g.tab_hit(765, 503, (x + w / 2) as f32, (y + h / 2) as f32),
                Some(name)
            );
        }
        g.inventory.push(InvItemView {
            slot: 27,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        });
        let x = layout.cells_x() + 3 * layout.cell_width(4) + 10;
        let y = layout.inventory_y() + 6 * layout.cell_h + 10;
        assert!(matches!(
            g.click_panel(765., 503., x as f32, y as f32, false),
            Some(Command::ItemAction { slot: 27, .. })
        ));
        g.options.fixed = false;
        assert_eq!(g.chat_rect(765, 503), [0, 302, 519, 165]);
        assert!(!g.hud_contains(765, 503, (518., 502.)));
    }
    #[test]
    fn fixed_hud_without_cache_draws_the_map_compass_orbs_and_chat() {
        let mut g = game();
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        g.draw_interface(&mut screen, &mut font);
        let pixel = |x: i32, y: i32| screen.buf[y as usize * 765 + x as usize];
        assert_eq!(pixel(400, 200), 0);
        assert_ne!(pixel(100, 362), 0);
        assert_ne!(pixel(500, 498), 0);
        let (mx, my) = g.map_origin(765);
        assert_eq!(pixel(mx + 76, my + 76), WHITE);
        assert_eq!(
            g.minimap_click(765, (mx + 76) as f32, (my + 76) as f32),
            Some((g.player.x, g.player.y))
        );
        let [cx, cy, cw, ch] = g.fixed_frame.compass;
        assert_eq!(pixel(cx + cw / 2, cy + ch / 2 - 10), WHITE);
        for orb in [Orb::Health, Orb::Prayer, Orb::Run, Orb::Summoning] {
            let [x, y, w, h] = g.orb_rect(orb, 765);
            assert_ne!(pixel(x, y), 0);
            assert_eq!(
                g.minimap_click(765, (x + w / 2) as f32, (y + h / 2) as f32),
                None
            );
        }
        let [x, y, _, _] = g.map_button_rect(765);
        assert_eq!(g.minimap_click(765, x as f32 + 2., y as f32 + 2.), None);
    }

    #[test]
    #[ignore = "requires the user's revision-530 cache in RS2009_CACHE"]
    fn fixed_hud_renders_cache_548_with_index_8_orbs_and_compass() {
        let path = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let mut game = GameState::new(
            Some(std::path::Path::new(&path)),
            "Test".into(),
            "tester".into(),
        );
        game.options.fixed = true;
        assert!(game.ifaces.group(548).is_some());
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        game.draw_interface(&mut screen, &mut font);
        let pixel = |x: i32, y: i32| screen.buf[y as usize * 765 + x as usize];
        for (orb, color) in [(Orb::Health, 0xffc02c02), (Orb::Prayer, 0xffcbe4cf)] {
            let [x, y, _, _] = game.orb_rect(orb, 765);
            assert_eq!(pixel(x + 17, y + 17), color);
        }
        let [x, y, _, _] = game.fixed_frame.compass;
        assert_eq!(pixel(x + 16, y + 16), 0xfff6f5f1);
        assert_ne!(pixel(500, 498), 0);
    }
}
