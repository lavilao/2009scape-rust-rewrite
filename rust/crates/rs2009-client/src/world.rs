//! World view: camera projection + terrain colors from the real 530 cache
//! (with a deterministic procedural fallback when the cache is absent).

use rs2009_protocol::cache::{DiskCache, FloorColors, LocEntry, TerrainChunk, TerrainTile};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Top-down camera. `zoom` = pixels per tile.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// Center of the view in world tiles.
    pub center_x: f32,
    pub center_y: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center_x: 3222.0,
            center_y: 3218.0,
            zoom: 22.0,
        }
    }
}

impl Camera {
    /// Projects a world tile coordinate (its center) to screen pixels.
    pub fn world_to_screen(
        &self,
        screen_w: f32,
        screen_h: f32,
        tile_x: u16,
        tile_y: u16,
    ) -> (f32, f32) {
        let sx = screen_w / 2.0 + (tile_x as f32 + 0.5 - (self.center_x + 0.5)) * self.zoom;
        let sy = screen_h / 2.0 + (tile_y as f32 + 0.5 - (self.center_y + 0.5)) * self.zoom;
        (sx, sy)
    }

    /// Inverse projection: screen pixels to the tile under them.
    pub fn screen_to_world(&self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> (u16, u16) {
        let tx = self.center_x + (sx - screen_w / 2.0) / self.zoom;
        let ty = self.center_y + (sy - screen_h / 2.0) / self.zoom;
        (
            tx.floor().clamp(0.0, 30000.0) as u16,
            ty.floor().clamp(0.0, 30000.0) as u16,
        )
    }

    /// Pans the camera by screen-pixel deltas.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        if rs2009_protocol::construction::private_region(self.center_x as u16, self.center_y as u16)
        {
            let anchor = |center: f32| (center / 128.0).floor() * 128.0 + 64.0;
            let x = anchor(self.center_x);
            let y = anchor(self.center_y);
            self.center_x = (self.center_x - dx / self.zoom).clamp(x - 18.0, x + 18.0);
            self.center_y = (self.center_y - dy / self.zoom).clamp(y - 18.0, y + 18.0);
            return;
        }
        self.center_x -= dx / self.zoom;
        self.center_y -= dy / self.zoom;
        self.clamp_to_world();
    }

    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(6.0, 64.0);
    }

    pub fn clamp_to_world(&mut self) {
        self.center_x = self.center_x.clamp(2000.0, 4400.0);
        self.center_y = self.center_y.clamp(2000.0, 11000.0);
    }
}

/// Terrain source: real cache chunks (on demand) or procedural fallback.
pub struct WorldMap {
    cache: Option<DiskCache>,
    floor_colors: FloorColors,
    chunks: HashMap<(i32, i32), Option<TerrainChunk>>,
    /// Loc (map object) files per 64x64 region chunk, cached on demand.
    locs: HashMap<(i32, i32), Option<Arc<Vec<LocEntry>>>>,
}

impl Default for WorldMap {
    fn default() -> Self {
        Self {
            cache: None,
            floor_colors: FloorColors::default(),
            chunks: HashMap::new(),
            locs: HashMap::new(),
        }
    }
}

/// Deterministic fallback ground color (stable pseudo-noise so the world
/// looks the same every session). Water band east of Lumbridge keeps the
/// spawn peninsula readable.
pub fn fallback_color(x: u16, y: u16) -> (u8, u8, u8) {
    let h = x.wrapping_mul(0x9E37) ^ y.wrapping_mul(0x7F4A);
    if (3200..=3260).contains(&x) && (3200..=3260).contains(&y) {
        // spawn area: grass with a few darker patches
        let shade = (h % 5) as u8;
        match h % 11 {
            0 => (74, 96 + shade, 52),
            1 | 2 => (82, 104 + shade, 58),
            _ => (88, 110 + shade, 62),
        }
    } else {
        // outside: muted heath
        match h % 7 {
            0 => (70, 86 + (h % 3) as u8, 50),
            _ => (78, 92 + (h % 4) as u8, 56),
        }
    }
}

/// Deterministic fallback relief (world Y in tile units) for the no-cache
/// world: rolling hills from bilinearly-interpolated stable hash values on
/// an 8-tile grid (smooth, same world every session).
pub fn fallback_relief(x: u16, y: u16) -> f32 {
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let cell = 8.0;
    let (fx, fy) = (x as f32 / cell, y as f32 / cell);
    let (ix, iy) = (fx.floor() as u16, fy.floor() as u16);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let h = |cx: u16, cy: u16| {
        let v = cx.wrapping_mul(0x9E37) ^ cy.wrapping_mul(0x7F4A);
        (v % 9) as f32 * 0.3
    };
    let (h00, h10, h01, h11) = (h(ix, iy), h(ix + 1, iy), h(ix, iy + 1), h(ix + 1, iy + 1));
    lerp(lerp(h00, h10, tx), lerp(h01, h11, tx), ty)
}

impl WorldMap {
    /// Opens the world map from a cache directory when present.
    pub fn open(cache_dir: Option<&Path>) -> Self {
        let cache = cache_dir.and_then(|dir| DiskCache::open_optional(dir));
        if cache.is_some() {
            tracing::info!("world rendering from the real 530 cache");
        } else {
            tracing::info!("no cache found; using the procedural fallback world");
        }
        let floor_colors = cache.as_ref().map(FloorColors::load).unwrap_or_default();
        Self {
            cache,
            floor_colors,
            chunks: HashMap::new(),
            locs: HashMap::new(),
        }
    }

    pub fn has_cache(&self) -> bool {
        self.cache.is_some()
    }

    /// Read remote regions without filling the local scene's chunk caches.
    pub(crate) fn atlas_source(&self) -> Option<(&DiskCache, &FloorColors)> {
        let cache = self.cache.as_ref()?;
        cache.ref_table(rs2009_protocol::cache::MAP_INDEX).ok()?;
        Some((cache, &self.floor_colors))
    }

    fn chunk(&mut self, chunk_x: i32, chunk_y: i32) -> Option<&TerrainChunk> {
        if !self.chunks.contains_key(&(chunk_x, chunk_y)) {
            let chunk = self.cache.as_ref().and_then(|cache| {
                cache
                    .terrain_chunk(chunk_x, chunk_y)
                    .map_err(|err| {
                        tracing::warn!(error = %err, chunk_x, chunk_y, "terrain chunk failed");
                        None::<TerrainChunk>
                    })
                    .unwrap_or(None)
            });
            self.chunks.insert((chunk_x, chunk_y), chunk);
        }
        self.chunks
            .get(&(chunk_x, chunk_y))
            .and_then(|c| c.as_ref())
    }

    /// Final color for one tile (terrain color shaded by its height).
    pub fn tile_color(&mut self, x: u16, y: u16, plane: u8) -> (u8, u8, u8) {
        if let Some(tile) = self.tile(x, y, plane) {
            let (r, g, b) = self.floor_colors.color(tile.underlay, tile.overlay);
            // height shading: +1/3 brightness steps around the midpoint
            let shade = 0.8 + (tile.height.min(120) as f32 / 120.0) * 0.4;
            (
                (r as f32 * shade).clamp(0.0, 255.0) as u8,
                (g as f32 * shade).clamp(0.0, 255.0) as u8,
                (b as f32 * shade).clamp(0.0, 255.0) as u8,
            )
        } else {
            fallback_color(x, y)
        }
    }

    /// Partial overlays still use the existing flat preview until the scene
    /// builds their shaped triangles; do not stretch textures over them.
    pub(crate) fn tile_texture(&mut self, x: u16, y: u16, plane: u8) -> Option<(u16, u16)> {
        let tile = self.tile(x, y, plane)?;
        if tile.overlay != 0 && tile.overlay_shape != 0 {
            return None;
        }
        self.floor_colors.texture(tile.underlay, tile.overlay)
    }

    /// Whether a tile blocks movement according to the terrain (best effort).
    pub fn blocked(&mut self, x: u16, y: u16, plane: u8) -> bool {
        let chunk_x = (x as i32) / 64;
        let chunk_y = (y as i32) / 64;
        match self.chunk(chunk_x, chunk_y) {
            Some(chunk) => {
                let lx = (x % 64) as usize;
                let ly = (y % 64) as usize;
                !chunk.is_walkable(lx, ly, plane)
            }
            None => false,
        }
    }

    /// Raw terrain tile (copy) for mesh building.
    pub fn tile(&mut self, x: u16, y: u16, plane: u8) -> Option<TerrainTile> {
        let chunk_x = (x as i32) / 64;
        let chunk_y = (y as i32) / 64;
        self.chunk(chunk_x, chunk_y)
            .map(|chunk| chunk.tiles[plane as usize][(x % 64) as usize][(y % 64) as usize])
    }

    /// Object placements of region chunk `(rx, ry)` (the `l{rx}_{ry}`
    /// map file), cached. `None` when the chunk has no locs or no cache.
    pub fn locs_chunk(&mut self, rx: i32, ry: i32) -> Option<Arc<Vec<LocEntry>>> {
        if !self.locs.contains_key(&(rx, ry)) {
            let locs = self.cache.as_ref().and_then(|cache| {
                cache
                    .locs_chunk(rx, ry)
                    .map_err(|err| {
                        tracing::warn!(error = %err, rx, ry, "locs chunk failed");
                        None::<Vec<LocEntry>>
                    })
                    .unwrap_or(None)
                    .map(Arc::new)
            });
            self.locs.insert((rx, ry), locs);
        }
        self.locs.get(&(rx, ry)).and_then(|l| l.clone())
    }

    /// World-space Y of the terrain corner at grid point (x, y). The RS map
    /// format stores one explicit height per tile and interpolates the rest;
    /// here an unset corner takes the average of its 8 neighbors' explicit
    /// heights (0 when none), which keeps hills rolling instead of spiky.
    /// Height units: the byte value of the map file over 16 = tile units
    /// (the period client multiplies by 8 in a 128-unit tile).
    pub fn corner_height(&mut self, x: u16, y: u16, plane: u8) -> f32 {
        if rs2009_protocol::construction::private_region(x, y) {
            return 0.0;
        }
        let scale = |h: u8| h as f32 / 16.0;
        let explicit = |map: &mut Self, x: u16, y: u16| {
            map.tile(x, y, plane)
                .map(|t| {
                    if t.height != 0 {
                        Some(scale(t.height))
                    } else {
                        None
                    }
                })
                .flatten()
        };
        if let Some(h) = explicit(self, x, y) {
            return h;
        }
        // average the explicit neighbors (falling back to the deterministic
        // fallback relief when no cache is present at all)
        let mut sum = 0.0;
        let mut count = 0;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx > u16::MAX as i32 || ny > u16::MAX as i32 {
                    continue;
                }
                if let Some(h) = explicit(self, nx as u16, ny as u16) {
                    sum += h;
                    count += 1;
                }
            }
        }
        if count > 0 {
            return sum / count as f32;
        }
        if self.has_cache() {
            0.0
        } else {
            fallback_relief(x, y)
        }
    }

    /// Height on the SW–NE diagonal used by mesh::terrain_tile.
    pub fn surface_height(&mut self, x: f32, y: f32, plane: u8) -> f32 {
        let (x, y) = (x.clamp(0.0, 30000.0), y.clamp(0.0, 30000.0));
        let (u, v) = (x.fract(), y.fract());
        let (x, y) = (x as u16, y as u16);
        let sw = self.corner_height(x, y, plane);
        let ne = self.corner_height(x + 1, y + 1, plane);
        if u >= v {
            sw * (1.0 - u) + ne * v + self.corner_height(x + 1, y, plane) * (u - v)
        } else {
            sw * (1.0 - v) + ne * u + self.corner_height(x, y + 1, plane) * (v - u)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trip() {
        let cam = Camera {
            center_x: 3222.0,
            center_y: 3218.0,
            zoom: 24.0,
        };
        let (w, h) = (800.0, 600.0);
        for (tx, ty) in [(3222u16, 3218u16), (3230, 3195), (3195, 3240)] {
            let (sx, sy) = cam.world_to_screen(w, h, tx, ty);
            let (bx, by) = cam.screen_to_world(w, h, sx + 12.0, sy + 12.0);
            // ±1 tile tolerance (rounding to the containing tile)
            assert!((bx as i32 - tx as i32).abs() <= 1);
            assert!((by as i32 - ty as i32).abs() <= 1);
        }
    }

    #[test]
    fn screen_center_maps_to_camera_center() {
        let cam = Camera::default();
        let (sx, sy) = cam.world_to_screen(640.0, 480.0, 3222, 3218);
        assert!((sx - 320.0).abs() < 0.01);
        assert!((sy - 240.0).abs() < 0.01);
    }

    #[test]
    fn pan_and_zoom_clamp() {
        let mut cam = Camera::default();
        cam.pan(800.0, 0.0);
        cam.pan(-1600.0, 0.0);
        cam.zoom_by(100.0);
        assert_eq!(cam.zoom, 64.0);
        cam.zoom_by(0.001);
        assert_eq!(cam.zoom, 6.0);
        cam.center_x = 99999.0;
        cam.clamp_to_world();
        assert!(cam.center_x <= 4400.0);
    }

    #[test]
    fn fallback_world_is_deterministic() {
        let a = fallback_color(3222, 3218);
        let b = fallback_color(3222, 3218);
        assert_eq!(a, b);
        // spawn area stays green-ish
        let (r, g, bl) = a;
        assert!(g > r && g > bl, "grass: g={g} r={r} b={bl}");
        assert_eq!(fallback_color(0, 0), fallback_color(0, 0));
    }

    #[test]
    fn world_map_without_cache_uses_fallback() {
        let mut map = WorldMap::default();
        assert!(!map.has_cache());
        assert_eq!(map.tile_color(3222, 3218, 0), fallback_color(3222, 3218));
        assert!(!map.blocked(3222, 3218, 0));
    }
}
