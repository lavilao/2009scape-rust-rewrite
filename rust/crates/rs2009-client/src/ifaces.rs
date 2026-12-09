//! The real 530 interface widget engine (issue #56): loads the IF
//! definitions from cache index 3 (see `rs2009_protocol::interfaces`,
//! 834 groups / 31,622 components decode) and renders the widget tree
//! with the RS layout modes — layers, rectangles, text and item grids,
//! driven by the authentic layouts instead of hand-drawn panels.
//!
//! Sprites (index 8) and models render as placeholder outlines until the
//! sprite decoder lands; script hooks (listeners/triggers) are not needed
//! by this port's screens.

use crate::render::{Font, Screen, BLACK, GOLD};
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::interfaces::InterfaceDef;
use std::collections::HashMap;

/// All interface groups loaded from the cache.
pub struct InterfaceStore {
    groups: HashMap<i32, Vec<Option<InterfaceDef>>>,
}

impl InterfaceStore {
    /// Loads every interface group from the cache directory. Empty when
    /// no cache is available (the client falls back to custom panels).
    pub fn open(cache_dir: Option<&std::path::Path>) -> Self {
        let mut groups = HashMap::new();
        let Some(dir) = cache_dir else {
            return Self { groups };
        };
        let Ok(cache) = DiskCache::open(dir) else {
            return Self { groups };
        };
        let Ok(table) = cache.ref_table(3) else {
            return Self { groups };
        };
        for &group in table.ids.iter() {
            let Ok(files) = cache.group_files(3, group) else {
                continue;
            };
            let max = files
                .iter()
                .map(|(f, _)| *f as usize + 1)
                .max()
                .unwrap_or(0);
            let mut comps: Vec<Option<InterfaceDef>> = vec![None; max];
            for (file, data) in files {
                let id = ((group as i32) << 16) | file as i32;
                if let Ok(def) = rs2009_protocol::interfaces::decode_interface(id, &data) {
                    comps[file as usize] = Some(def);
                }
            }
            groups.insert(group as i32, comps);
        }
        Self { groups }
    }

    /// A group's components (`None` for unused ids).
    pub fn group(&self, group: i32) -> Option<&[Option<InterfaceDef>]> {
        self.groups.get(&group).map(|v| v.as_slice())
    }

    /// Whether the real layouts are loaded.
    pub fn is_loaded(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Looks a component up by group + child.
    pub fn component(&self, group: i32, child: i32) -> Option<&InterfaceDef> {
        self.groups.get(&group)?.get(child as usize)?.as_ref()
    }
}

/// One laid-out widget rectangle.
#[derive(Debug, Clone, Copy)]
pub struct WidgetRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Resolves a component's size inside its parent (the RS layout modes).
fn layout(parent: WidgetRect, d: &InterfaceDef) -> WidgetRect {
    let w = match d.width_mode {
        2 => parent.w, // fill parent
        1 => (parent.w + d.original_width as i32).max(0),
        3 => parent.w, // grid sizing falls back to fill
        _ => d.original_width as i32,
    };
    let h = match d.height_mode {
        2 => parent.h,
        1 => (parent.h + d.original_height as i32).max(0),
        3 => parent.h,
        _ => d.original_height as i32,
    };
    let x = match d.x_mode {
        1 => parent.x + (parent.w - w) / 2 + d.original_x as i32,
        2 => parent.x + parent.w - w + d.original_x as i32,
        3 | 4 => parent.x + parent.w / 2 - w / 2 + d.original_x as i32,
        _ => parent.x + d.original_x as i32,
    };
    let y = match d.y_mode {
        1 => parent.y + (parent.h - h) / 2 + d.original_y as i32,
        2 => parent.y + parent.h - h + d.original_y as i32,
        3 | 4 => parent.y + parent.h / 2 - h / 2 + d.original_y as i32,
        _ => parent.y + d.original_y as i32,
    };
    WidgetRect { x, y, w, h }
}

/// The renderer's per-draw context: text overrides by child id (e.g. the
/// live quest names in interface 275's `qjN` slots).
pub struct WidgetDraw<'a> {
    pub store: &'a InterfaceStore,
    pub group: i32,
    /// child id → replacement text (dynamic rows).
    pub overrides: &'a dyn Fn(i32, &InterfaceDef) -> Option<String>,
    /// child id → colour override (status colours).
    pub colors: &'a dyn Fn(i32, &InterfaceDef) -> Option<u32>,
    /// The real sprite packs (issue #57): kind-5 components draw their
    /// authentic graphics instead of placeholder outlines.
    pub sprites: Option<&'a mut crate::sprites::SpriteCache>,
}

/// Draws one interface group into the screen at `origin`.
pub fn draw_interface(
    screen: &mut Screen,
    font: &mut Font,
    ctx: &mut WidgetDraw,
    origin: (i32, i32),
) {
    let Some(group) = ctx.store.group(ctx.group) else {
        return;
    };
    // roots: components without a parent inside this group
    let root = WidgetRect {
        x: origin.0,
        y: origin.1,
        w: screen.width as i32,
        h: screen.height as i32,
    };
    for (child, def) in group.iter().enumerate() {
        let Some(def) = def else { continue };
        if def.parent_id != -1 {
            continue; // drawn through the tree below
        }
        draw_component(screen, font, ctx, def, root, 0);
    }
}

/// Draws a component and its children (depth-limited for safety).
fn draw_component(
    screen: &mut Screen,
    font: &mut Font,
    ctx: &mut WidgetDraw,
    d: &InterfaceDef,
    parent: WidgetRect,
    depth: usize,
) {
    if depth > 8 || d.hidden {
        return;
    }
    let rect = layout(parent, d);
    match d.kind {
        // layer: background + children
        0 => {
            if d.opacity > 0 {
                screen.blend_rect(rect.x, rect.y, rect.w, rect.h, 0x32_20_14, d.opacity);
            }
            draw_children(screen, font, ctx, d, rect, depth);
        }
        // rectangle: filled or outline
        3 => {
            let rgb = d.text_color & 0xFFFFFF;
            let (r, g, b) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
            if d.filled {
                screen.blend_rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    (r as u32) << 16 | (g as u32) << 8 | b as u32,
                    d.opacity.max(1),
                );
            } else {
                screen.rect_outline(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    (r as u32) << 16 | (g as u32) << 8 | b as u32,
                );
            }
            draw_children(screen, font, ctx, d, rect, depth);
        }
        // text
        4 => {
            let text = (ctx.overrides)(d.child(), d)
                .or_else(|| d.text.clone())
                .unwrap_or_default();
            if !text.is_empty() {
                let color = (ctx.colors)(d.child(), d).unwrap_or(d.text_color) & 0xFFFFFF;
                let (r, g, b) = (
                    (color >> 16) as u32,
                    ((color >> 8) & 0xFF) as u32,
                    (color & 0xFF) as u32,
                );
                let rgb = (r << 16) | (g << 8) | b;
                let align_center = d.x_text_alignment == 1;
                let tx = if align_center {
                    rect.x + rect.w / 2 - (text.len() as i32 * 6)
                } else {
                    rect.x
                };
                font.draw(screen, tx, rect.y, 12, rgb, d.text_shadowed, &text);
            }
        }
        // sprite: the real index-8 graphics (#57), placeholder otherwise
        5 => {
            if d.sprite_id != -1 {
                let pack = ctx
                    .sprites
                    .as_deref_mut()
                    .and_then(|sprites| sprites.pack(d.sprite_id as u16));
                match pack {
                    Some(pack) => {
                        crate::sprites::SpriteCache::draw(screen, &pack, 0, rect.x, rect.y);
                    }
                    None => {
                        screen.rect_outline(rect.x, rect.y, rect.w.max(1), rect.h.max(1), GOLD);
                    }
                }
            }
        }
        // item grid: draw the cell lattice
        2 | 7 => {
            let cols = d.original_width.max(1) as i32;
            let rows = d.original_height.max(1) as i32;
            let pitch_x = d.x_pitch as i32;
            let pitch_y = d.y_pitch as i32;
            for row in 0..rows {
                for col in 0..cols {
                    let cx = rect.x + col * pitch_x;
                    let cy = rect.y + row * pitch_y;
                    if pitch_x > 4 && pitch_y > 4 {
                        screen.rect_outline(cx, cy, pitch_x.max(1), pitch_y.max(1), 0x30_30_30);
                    }
                }
            }
        }
        // model / graphic: placeholder outline
        1 | 6 => {
            screen.rect_outline(rect.x, rect.y, rect.w.max(1), rect.h.max(1), 0x44_44_44);
        }
        _ => {}
    }
}

fn draw_children(
    screen: &mut Screen,
    font: &mut Font,
    ctx: &mut WidgetDraw,
    parent_def: &InterfaceDef,
    parent: WidgetRect,
    depth: usize,
) {
    let Some(group) = ctx.store.group(ctx.group) else {
        return;
    };
    for (child, def) in group.iter().enumerate() {
        let Some(def) = def else { continue };
        if def.parent_id == parent_def.id {
            draw_component(screen, font, ctx, def, parent, depth + 1);
        }
    }
}

/// The quest journal (interface 275) drawn from the real layouts: the
/// `qjN` text slots carry the live quest names, colour-coded by status.
pub fn draw_quest_journal(
    screen: &mut Screen,
    font: &mut Font,
    store: &InterfaceStore,
    quests: &[(String, u8)],
) {
    let panel = WidgetRect {
        x: 40,
        y: 36,
        w: (screen.width as i32) - 80,
        h: 330,
    };
    // frame
    screen.blend_rect(panel.x, panel.y, panel.w, panel.h, BLACK, 220);
    screen.rect_outline(panel.x, panel.y, panel.w, panel.h, GOLD);
    if !store.is_loaded() {
        // no cache: the caller falls back to its own drawing
        return;
    }
    let overrides = |child: i32, d: &InterfaceDef| -> Option<String> {
        // the real quest slots are named qj1..qjN; map row-wise
        let name = d.text.as_deref()?;
        let row = name
            .strip_prefix("qj")
            .and_then(|n| n.parse::<usize>().ok())?;
        let idx = row.checked_sub(1)?;
        quests.get(idx).map(|(name, _)| name.clone())
    };
    let colors = |child: i32, d: &InterfaceDef| -> Option<u32> {
        let name = d.text.as_deref()?;
        let row = name
            .strip_prefix("qj")
            .and_then(|n| n.parse::<usize>().ok())?;
        let idx = row.checked_sub(1)?;
        quests.get(idx).map(|(_, stage)| match stage {
            0 => 0x7F_7F_7F,   // not started: grey
            100 => 0x00_FF_00, // complete: green
            _ => 0x00_FF_FF,   // in progress: cyan
        })
    };
    let mut ctx = WidgetDraw {
        store,
        group: 275,
        overrides: &overrides,
        colors: &colors,
        sprites: None,
    };
    draw_interface(screen, font, &mut ctx, (panel.x + 10, panel.y + 26));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: i32, kind: u8, x: i16, y: i16, w: u16, h: u16) -> InterfaceDef {
        InterfaceDef {
            id,
            kind,
            original_x: x,
            original_y: y,
            original_width: w,
            original_height: h,
            ..Default::default()
        }
    }

    #[test]
    fn layout_modes() {
        let parent = WidgetRect {
            x: 100,
            y: 100,
            w: 200,
            h: 100,
        };
        // fixed
        let fixed = layout(parent, &def(1, 0, 10, 20, 30, 40));
        assert_eq!((fixed.x, fixed.y, fixed.w, fixed.h), (110, 120, 30, 40));
        // fill parent
        let fill = def(1, 0, 0, 0, 5, 5);
        let mut d = def(1, 0, 0, 0, 5, 5);
        d.width_mode = 2;
        d.height_mode = 2;
        let _ = fill;
        let filled = layout(parent, &d);
        assert_eq!((filled.w, filled.h), (200, 100));
        // center x
        let mut d = def(1, 0, 0, 0, 50, 10);
        d.x_mode = 1;
        let centered = layout(parent, &d);
        assert_eq!(centered.x, 100 + (200 - 50) / 2);
    }

    #[test]
    fn empty_store_renders_nothing() {
        let store = InterfaceStore::open(None);
        assert!(!store.is_loaded());
        let mut screen = Screen::new(64, 48);
        let mut font = Font::embedded();
        draw_quest_journal(&mut screen, &mut font, &store, &[]);
        // just the frame gets drawn; no panic is the assertion
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    /// Cache-gated (ignored): renders the real quest journal layouts
    /// (interface 275, 311 components) from the actual 530 cache.
    #[test]
    #[ignore]
    fn renders_real_quest_journal() {
        let cache = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let store = InterfaceStore::open(std::path::Path::new(&cache).parent());
        let store = if store.is_loaded() {
            store
        } else {
            InterfaceStore::open(Some(std::path::Path::new(&cache)))
        };
        assert!(store.is_loaded(), "interface store loaded");
        assert!(
            store.group(275).map(|g| g.len()).unwrap_or(0) > 100,
            "275 components"
        );
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        let quests: Vec<(String, u8)> = (0..30)
            .map(|i| (format!("Quest {i}"), if i % 3 == 0 { 100 } else { 1 }))
            .collect();
        draw_quest_journal(&mut screen, &mut font, &store, &quests);
        // the panel region must not be fully black
        let mut lit = 0usize;
        for y in 40..(40 + 300) {
            for x in 60..600 {
                if screen.buf[y * screen.width + x] != 0 {
                    lit += 1;
                }
            }
        }
        assert!(lit > 2000, "journal drew pixels (lit {lit})");
    }
}
