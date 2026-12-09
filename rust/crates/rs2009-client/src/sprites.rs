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
        }
    }

    pub fn has_cache(&self) -> bool {
        self.cache.is_some()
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
        let group = self
            .cache
            .as_ref()
            .and_then(|c| c.ref_table(8).ok().and_then(|t| t.find_name(name)));
        self.named.insert(name, group);
        match group {
            Some(group) => self.pack(group),
            None => None,
        }
    }

    /// Draws `child` of `pack` 1:1 at (`x`, `y`); palette index 0 is
    /// transparent. Returns the child's drawn size.
    pub fn draw(
        screen: &mut Screen,
        pack: &SpritePack,
        child: usize,
        x: i32,
        y: i32,
    ) -> (u32, u32) {
        let Some(c) = pack.children.get(child) else {
            return (0, 0);
        };
        let (w, h) = (c.width as usize, c.height as usize);
        for row in 0..h {
            let py = y + row as i32 + c.offset_y as i32;
            if py < 0 || py >= screen.height as i32 {
                continue;
            }
            for col in 0..w {
                let idx = c.pixels[row * w + col] as usize;
                if idx == 0 {
                    continue; // transparent
                }
                let Some(rgb) = pack.palette.get(idx) else {
                    continue;
                };
                let px = x + col as i32 + c.offset_x as i32;
                if px < 0 || px >= screen.width as i32 {
                    continue;
                }
                screen.buf[py as usize * screen.width + px as usize] =
                    0xFF_00_00_00 | (rgb & 0xFF_FF_FF);
            }
        }
        (c.width as u32, c.height as u32)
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
        Self::draw(screen, &pack, child, x, y);
        true
    }

    /// The child of a pack, if loaded.
    pub fn child_of(pack: &SpritePack, child: usize) -> Option<&SpriteChild> {
        pack.children.get(child)
    }
}

/// The login-screen constants (ids verified against the real 530 cache
/// with the sprite probe): the 956x503 title background, the logo and
/// the two title buttons.
pub const TITLE_BG_GROUP: u16 = 1407;
pub const LOGO_NAME: &str = "logo";
pub const TITLE_BUTTON_NAME: &str = "titlebutton";

/// The game-frame tab icons (interface 548 children c27..c33 left row,
/// c45..c51 right row) with their sprite ids — combat, skills, quest,
/// inventory, equipment, prayer, magic, friends, ignore, clan chat,
/// settings, emotes, music, run.
pub const TAB_ICONS: [(&str, u16, u16, u16); 14] = [
    // (label, sprite group, 548 child, row position hint)
    ("Combat", 1242, 27, 0),
    ("Skills", 904, 28, 0),
    ("Quests", 905, 29, 1),
    ("Inventory", 1241, 30, 2),
    ("Equipment", 907, 31, 3),
    ("Prayer", 908, 32, 4),
    ("Magic", 909, 33, 5),
    ("Friends", 168, 45, 0),
    ("Ignore", 898, 46, 1),
    ("Clan", 899, 47, 2),
    ("Settings", 900, 48, 3),
    ("Emotes", 901, 49, 4),
    ("Music", 902, 50, 5),
    ("Run", 903, 51, 6),
];

#[cfg(test)]
mod tests {
    use super::*;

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
