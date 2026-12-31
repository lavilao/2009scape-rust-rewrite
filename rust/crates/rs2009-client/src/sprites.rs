//! The real 530 sprite cache (issue #57): index-8 sprite packs decoded
//! by `rs2009_protocol::cache::decode_sprite_pack` (the 435-series
//! tail-first layout), drawn 1:1 into the software screen — the title
//! background, the logo, the bank/shop frames and the tab icons all
//! come from the authentic graphics.

use crate::render::Screen;
use rs2009_protocol::cache::{DiskCache, SpriteChild, SpritePack};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Lazy pack cache in the `ModelCache` style: ids resolve on first use.
pub struct SpriteCache {
    cache: Option<DiskCache>,
    packs: HashMap<u16, Option<Arc<SpritePack>>>,
    named: HashMap<&'static str, Option<u16>>,
    hud_font: Option<Option<crate::bitmap_font::BitmapFont>>,
}

impl Default for SpriteCache {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SpriteCache {
    pub fn new(cache_dir: Option<&Path>) -> Self {
        Self {
            cache: cache_dir.and_then(DiskCache::open_optional),
            packs: HashMap::new(),
            named: HashMap::new(),
            hud_font: None,
        }
    }

    pub fn has_cache(&self) -> bool {
        self.cache.is_some()
    }

    pub(crate) fn draw_hud_number(
        &mut self,
        screen: &mut Screen,
        rect: [i32; 4],
        value: u8,
        color: u32,
    ) -> bool {
        let font = self.hud_font.get_or_insert_with(|| {
            self.cache
                .as_ref()
                .and_then(crate::bitmap_font::BitmapFont::load)
        });
        if let Some(font) = font {
            font.draw_number(screen, rect, value, color);
            true
        } else {
            false
        }
    }

    pub(crate) fn draw_hud_text(
        &mut self,
        screen: &mut Screen,
        rect: [i32; 4],
        text: &str,
        color: u32,
        centered_vertically: bool,
    ) -> bool {
        let font = self.hud_font.get_or_insert_with(|| {
            self.cache
                .as_ref()
                .and_then(crate::bitmap_font::BitmapFont::load)
        });
        if let Some(font) = font {
            font.draw_text(screen, rect, text, color, centered_vertically);
            true
        } else {
            false
        }
    }

    /// Sprite pack `group` (index 8), cached. `None` = absent/undecodable.
    pub fn pack(&mut self, group: u16) -> Option<Arc<SpritePack>> {
        if let Some(p) = self.packs.get(&group) {
            return p.clone();
        }
        let pack = self
            .cache
            .as_ref()
            .and_then(|c| c.sprite_pack(group).ok().flatten())
            .map(Arc::new);
        self.packs.insert(group, pack.clone());
        pack
    }

    /// Sprite pack by reference-table name ("logo", "titlebutton"...).
    pub fn pack_named(&mut self, name: &'static str) -> Option<Arc<SpritePack>> {
        if let Some(cached) = self.named.get(name) {
            return match cached {
                Some(group) => self.pack(*group),
                None => None,
            };
        }
        let group = name
            .strip_prefix("graphic_")
            .and_then(|id| id.parse::<u16>().ok())
            .or_else(|| {
                self.cache
                    .as_ref()
                    .and_then(|c| c.ref_table(8).ok().and_then(|t| t.find_name(name)))
            });
        self.named.insert(name, group);
        match group {
            Some(group) => self.pack(group),
            None => None,
        }
    }

    /// Draws a child on its original canvas at (`x`, `y`).
    pub fn draw(
        screen: &mut Screen,
        pack: &SpritePack,
        child: usize,
        x: i32,
        y: i32,
    ) -> (u32, u32) {
        Self::draw_where(screen, pack, child, x, y, |_, _| true)
    }

    pub(crate) fn draw_where(
        screen: &mut Screen,
        pack: &SpritePack,
        child: usize,
        x: i32,
        y: i32,
        visible: impl Fn(i32, i32) -> bool,
    ) -> (u32, u32) {
        let Some(c) = pack.children.get(child) else {
            return (0, 0);
        };
        let (w, h) = (i32::from(c.width), i32::from(c.height));
        let x = x + i32::from(c.offset_x);
        let y = y + i32::from(c.offset_y);
        for py in y.max(0)..(y + h).min(screen.height as i32) {
            for px in x.max(0)..(x + w).min(screen.width as i32) {
                if visible(px, py) {
                    let src = ((py - y) * w + (px - x)) as usize;
                    let dst = py as usize * screen.width + px as usize;
                    draw_pixel(screen, pack, c, src, dst);
                }
            }
        }
        (u32::from(c.width), u32::from(c.height))
    }

    /// Draws a named pack's authored canvas centered over a point on the HUD.
    pub(crate) fn draw_centered_named(
        &mut self,
        screen: &mut Screen,
        name: &'static str,
        child: usize,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(pack) = self.pack_named(name) else {
            return false;
        };
        Self::draw(
            screen,
            &pack,
            child,
            x - i32::from(pack.max_width) / 2,
            y - i32::from(pack.max_height) / 2,
        )
        .0 != 0
    }

    /// Draws child `child` of pack `group` at (`x`, `y`) — convenience
    /// for one-off sprites (the logo, the title buttons).
    pub fn draw_pack(
        &mut self,
        screen: &mut Screen,
        group: u16,
        child: usize,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(pack) = self.pack(group) else {
            return false;
        };
        Self::draw(screen, &pack, child, x, y).0 != 0
    }

    pub fn draw_named(
        &mut self,
        screen: &mut Screen,
        name: &'static str,
        child: usize,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(pack) = self.pack_named(name) else {
            return false;
        };
        Self::draw(screen, &pack, child, x, y).0 != 0
    }

    /// A tiled widget backing, clipped to the requested destination rectangle.
    pub fn tile_named(
        &mut self,
        screen: &mut Screen,
        name: &'static str,
        child: usize,
        rect: [i32; 4],
    ) {
        if let Some(pack) = self.pack_named(name) {
            self.blit_region(screen, &pack, child, rect, true);
        }
    }

    pub fn blit_region(
        &self,
        screen: &mut Screen,
        pack: &SpritePack,
        child: usize,
        [x, y, w, h]: [i32; 4],
        tiled: bool,
    ) {
        let Some(sprite) = pack.children.get(child) else {
            return;
        };
        let sw = sprite.width as i32;
        let sh = sprite.height as i32;
        if sw == 0 || sh == 0 || w <= 0 || h <= 0 {
            return;
        }
        for dy in y.max(0)..(y + h).min(screen.height as i32) {
            let sy = if tiled {
                (dy - y) % sh
            } else {
                (dy - y) * sh / h
            };
            let dst = dy as usize * screen.width;
            for dx in x.max(0)..(x + w).min(screen.width as i32) {
                let sx = if tiled {
                    (dx - x) % sw
                } else {
                    (dx - x) * sw / w
                };
                let src = (sy * sw + sx) as usize;
                draw_pixel(screen, pack, sprite, src, dst + dx as usize);
            }
        }
    }

    /// The child of a pack, if loaded.
    pub fn child_of(pack: &SpritePack, child: usize) -> Option<&SpriteChild> {
        pack.children.get(child)
    }
}

fn draw_pixel(
    screen: &mut Screen,
    pack: &SpritePack,
    sprite: &SpriteChild,
    src: usize,
    dst: usize,
) {
    let index = usize::from(sprite.pixels[src]);
    let alpha = sprite
        .alpha
        .as_ref()
        .map_or(if index == 0 { 0 } else { 255 }, |a| a[src]);
    if alpha != 0 {
        if let Some(&rgb) = pack.palette.get(index) {
            screen.blend_px(dst, rgb, u32::from(alpha));
        }
    }
}

/// The login-screen constants (ids verified against the real 530 cache
/// with the sprite probe): the 956x503 title background, the logo and
/// the two title buttons.
pub const TITLE_BG_GROUP: u16 = 1407;
pub const LOGO_NAME: &str = "logo";
pub const TITLE_BUTTON_NAME: &str = "titlebutton";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_alpha_composites_into_the_transparent_hud() {
        let pack = SpritePack {
            max_width: 2,
            max_height: 1,
            palette: vec![0, 0xff0000],
            children: vec![SpriteChild {
                offset_x: 0,
                offset_y: 0,
                width: 2,
                height: 1,
                pixels: vec![1, 0],
                alpha: Some(vec![128; 2]),
            }],
        };
        let mut screen = Screen::new(2, 1);
        screen.buf[0] = 0xff0000ff;
        SpriteCache::draw(&mut screen, &pack, 0, 0, 0);
        assert_eq!(screen.buf, [0xff80007f, 0x80000000]);
    }

    #[test]
    fn draws_a_two_color_sprite() {
        let pack = SpritePack {
            max_width: 2,
            max_height: 2,
            palette: vec![0, 0xFF_00_00],
            children: vec![SpriteChild {
                offset_x: 0,
                offset_y: 0,
                width: 2,
                height: 1,
                pixels: vec![1, 1],
                alpha: None,
            }],
        };
        let mut screen = Screen::new(4, 4);
        let (w, h) = SpriteCache::draw(&mut screen, &pack, 0, 1, 1);
        assert_eq!((w, h), (2, 1));
        // both pixels painted red, transparent index skipped elsewhere
        assert_eq!(screen.buf[1 * 4 + 1], 0xFF_FF_00_00);
        assert_eq!(screen.buf[1 * 4 + 2], 0xFF_FF_00_00);
        assert_eq!(screen.buf[0], 0, "outside stays transparent");
    }

    #[test]
    fn out_of_bounds_draw_is_safe() {
        let pack = SpritePack {
            max_width: 4,
            max_height: 4,
            palette: vec![0, 0x00_FF_00],
            children: vec![SpriteChild {
                offset_x: 0,
                offset_y: 0,
                width: 4,
                height: 4,
                pixels: vec![1; 16],
                alpha: None,
            }],
        };
        let mut screen = Screen::new(2, 2);
        SpriteCache::draw(&mut screen, &pack, 0, -5, -5); // clipped fully
        SpriteCache::draw(&mut screen, &pack, 0, 100, 100);
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    /// Cache-gated: the real title art decodes and paints the screen.
    #[test]
    #[ignore]
    fn renders_the_real_title_background() {
        let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let mut sprites = SpriteCache::new(Some(std::path::Path::new(&dir)));
        assert!(sprites.has_cache());
        let bg = sprites.pack(TITLE_BG_GROUP).expect("title bg pack");
        assert!(bg.max_width >= 900 && bg.max_height >= 500, "956x503");
        let logo = sprites.pack_named(LOGO_NAME).expect("logo");
        assert_eq!(logo.children.len(), 1);
        let mut screen = Screen::new(765, 503);
        SpriteCache::draw(&mut screen, &bg, 0, 0, 0);
        let lit = screen.buf.iter().filter(|p| **p != 0).count();
        assert!(lit > 200_000, "the title background paints (lit {lit})");
        // the logo paints over the background: sample the logo rect and
        // require the pixels there to have changed
        let before: Vec<u32> = (200..560)
            .flat_map(|x| (20..143).map(move |y| (x, y)))
            .map(|(x, y)| screen.buf[y * 765 + x])
            .collect();
        SpriteCache::draw(&mut screen, &logo, 0, 200, 20);
        let changed = (200..560)
            .flat_map(|x| (20..143).map(move |y| (x, y)))
            .zip(before.iter())
            .filter(|((x, y), b)| screen.buf[y * 765 + x] != **b)
            .count();
        assert!(
            changed > 1000,
            "the logo paints over the background ({changed})"
        );
    }
}

/// Resizeable interface 746: label, server button id, and index-8 sprite group.
/// These are individual packs in the 530 cache, not children of `side_icons`.
pub const HUD_TABS: [(&str, u8, u16); 14] = [
    ("Follower", 48, 1242),
    ("Combat", 41, 168),
    ("Skills", 42, 898),
    ("Quests", 43, 899),
    ("Inventory", 44, 900),
    ("Equipment", 45, 901),
    ("Prayer", 46, 902),
    ("Magic", 47, 903),
    ("Friends", 49, 904),
    ("Ignore", 50, 905),
    ("Clan", 51, 1241),
    ("Settings", 52, 907),
    ("Emotes", 53, 908),
    ("Music", 54, 909),
];
