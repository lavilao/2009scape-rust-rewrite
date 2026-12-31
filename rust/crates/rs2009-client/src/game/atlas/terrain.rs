use super::{Atlas, WorldMap, BAR};
use crate::{
    render::{pack, Screen},
    world::fallback_color,
};
use rs2009_protocol::cache::{DiskCache, FloorColors, LocEntry, TerrainChunk};
use std::time::{Duration, Instant};

const UNMAPPED: u32 = pack(29, 48, 56);
const WALL: u32 = pack(57, 46, 39);

impl Atlas {
    /// Fill the centre first. Bound the work per frame while panning over
    /// uncached terrain, then only copy pixels until the viewport changes.
    pub(super) fn draw_terrain(&mut self, screen: &mut Screen, map: &WorldMap) -> bool {
        screen.clear(UNMAPPED);
        let (w, h) = (screen.width as i32, screen.height as i32);
        let side = (64.0 * self.zoom) as i32;
        let (cx, cy) = self.project(w, h, 0.0, 0.0);
        let ox = cx - (self.zoom * 0.5).floor() as i32;
        let oy = cy + (self.zoom * 0.5).ceil() as i32;
        let xs = (-ox).div_euclid(side).max(0)..=(w - 1 - ox).div_euclid(side).min(1023);
        let ys = (oy - h + BAR).div_euclid(side).max(0)..=(oy - BAR - 1).div_euclid(side).min(1023);
        self.regions
            .retain(|(x, y), _| xs.contains(x) && ys.contains(y));
        let mut missing = Vec::new();
        for x in xs {
            for y in ys.clone() {
                let left = ox + x * side;
                let top = oy - (y + 1) * side;
                if let Some(pixels) = self.regions.get(&(x, y)) {
                    blit(screen, left, top, side, pixels);
                } else {
                    let distance = (left + side / 2 - w / 2).abs() + (top + side / 2 - h / 2).abs();
                    missing.push((distance, x, y, left, top));
                }
            }
        }
        if missing.is_empty() {
            return false;
        }
        let source = map.atlas_source();
        missing.sort_unstable();
        let start = Instant::now();
        for (_, x, y, left, top) in missing {
            let pixels = region(source, x, y, self.plane, side as usize);
            blit(screen, left, top, side, &pixels);
            self.regions.insert((x, y), pixels);
            if start.elapsed() >= Duration::from_millis(8) {
                return true;
            }
        }
        false
    }
}

fn blit(screen: &mut Screen, left: i32, top: i32, side: i32, pixels: &[u32]) {
    if pixels.is_empty() {
        return;
    }
    let x0 = left.max(0) as usize;
    let x1 = (left + side).min(screen.width as i32) as usize;
    for y in top.max(BAR)..(top + side).min(screen.height as i32 - BAR) {
        let dst = y as usize * screen.width + x0;
        let src = ((y - top) * side + x0 as i32 - left) as usize;
        screen.buf[dst..dst + x1 - x0].copy_from_slice(&pixels[src..src + x1 - x0]);
    }
}

fn region(
    source: Option<(&DiskCache, &FloorColors)>,
    x: i32,
    y: i32,
    plane: u8,
    side: usize,
) -> Vec<u32> {
    let Some((cache, floors)) = source else {
        return raster(side, |u, v| {
            let (r, g, b) = fallback_color((x * 64) as u16 + u as u16, (y * 64) as u16 + v as u16);
            pack(r, g, b)
        });
    };
    let Ok(Some(chunk)) = cache.terrain_chunk(x, y) else {
        return Vec::new();
    };
    let locs = cache.locs_chunk(x, y).ok().flatten().unwrap_or_default();
    paint(&chunk, &locs, floors, plane, side)
}

fn paint(
    chunk: &TerrainChunk,
    locs: &[LocEntry],
    floors: &FloorColors,
    plane: u8,
    side: usize,
) -> Vec<u32> {
    let mut walls = [[false; 64]; 64];
    for loc in locs.iter().filter(|loc| matches!(loc.loc_type, 0..=3 | 9)) {
        let (x, y) = (loc.x as usize, loc.y as usize);
        if chunk.collision_plane(x, y, plane) == loc.plane {
            walls[x][y] = true;
        }
    }
    raster(side, |x, y| {
        if walls[x][y] {
            return WALL;
        }
        let layer = chunk.collision_plane(x, y, plane);
        let tile = chunk.tiles[layer as usize][x][y];
        if layer != 0 && tile.underlay == 0 && tile.overlay == 0 {
            return UNMAPPED;
        }
        let (r, g, b) = floors.color(tile.underlay, tile.overlay);
        pack(r, g, b)
    })
}

/// Cache one pixel per sampled tile, expanded into opaque scanlines at the
/// current power-of-two zoom. Cache coordinates increase northwards.
fn raster(side: usize, sample: impl Fn(usize, usize) -> u32) -> Vec<u32> {
    let repeat = (side / 64).max(1);
    let step = (64 / side).max(1);
    let mut pixels = Vec::with_capacity(side * side);
    for row in (0..64).step_by(step) {
        let start = pixels.len();
        for x in (0..64).step_by(step) {
            let color = sample(x, 63 - row);
            pixels.resize(pixels.len() + repeat, color);
        }
        for _ in 1..repeat {
            pixels.extend_from_within(start..start + side);
        }
    }
    pixels
}
