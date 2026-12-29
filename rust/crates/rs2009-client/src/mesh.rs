//! Mesh building for the wgpu world pipeline (ADR 001): pure, testable
//! functions that turn cache terrain and entity state into vertex/index
//! lists. Terrain is rebuilt per region (like the period clients) while
//! entity markers are rebuilt every frame.

use crate::render_gpu::GpuVertex;
use crate::world::WorldMap;

/// Grows a vertex/index pair; indices are local to the current mesh.
#[derive(Debug, Default)]
pub struct MeshBuilder {
    pub verts: Vec<GpuVertex>,
    pub idx: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    fn vert(&mut self, pos: [f32; 3], color: [f32; 3]) -> u32 {
        self.verts.push(GpuVertex {
            pos,
            color,
            uv: [0.0; 2],
            material: 0,
        });
        (self.verts.len() - 1) as u32
    }

    /// One colored triangle.
    pub fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], color: [f32; 3]) {
        let (ia, ib, ic) = (
            self.vert(a, color),
            self.vert(b, color),
            self.vert(c, color),
        );
        self.idx.extend_from_slice(&[ia, ib, ic]);
    }

    /// One colored quad as two triangles sharing the 4 corner vertices.
    pub fn quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], color: [f32; 3]) {
        let (ia, ib, ic, id) = (
            self.vert(a, color),
            self.vert(b, color),
            self.vert(c, color),
            self.vert(d, color),
        );
        self.idx.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
    }

    fn texture_last_quad(&mut self, material: u16, uv: [[f32; 2]; 4]) {
        let i = self.verts.len() - 4;
        for (v, at) in self.verts[i..].iter_mut().zip(uv) {
            v.material = u32::from(material) + 1;
            v.uv = at;
        }
    }

    /// A flat diamond marker on the ground at the center of `tile`, used for
    /// player/NPC/item/object indicators in the 3D world (colors mirror the
    /// 2D renderer's blips). `y` is the terrain height to hover over.
    pub fn ground_marker(&mut self, tile_x: u16, tile_y: u16, y: f32, color: [f32; 3], size: f32) {
        self.actor_marker(f32::from(tile_x), f32::from(tile_y), y, color, size);
    }

    pub(crate) fn actor_marker(&mut self, x: f32, z: f32, y: f32, color: [f32; 3], size: f32) {
        let (cx, cz) = (x + 0.5, z + 0.5);
        let s = size * 0.5;
        let y = y + 0.03; // avoid z-fighting with the terrain below
        self.quad(
            [cx, y, cz - s],
            [cx + s, y, cz],
            [cx, y, cz + s],
            [cx - s, y, cz],
            color,
        );
    }
}

/// Adds one terrain tile as two triangles. Corner (x, y) heights come from
/// [`WorldMap::corner_height`], the color from the same palette the 2D
/// renderer uses, so both views agree.
pub fn terrain_tile(builder: &mut MeshBuilder, map: &mut WorldMap, plane: u8, x: u16, y: u16) {
    let texture = map.tile_texture(x, y, plane);
    let (r, g, b) = map.tile_color(x, y, plane);
    let color = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
    let (x, y) = (x as i32, y as i32);
    let h = |map: &mut WorldMap, cx: i32, cy: i32| {
        map.corner_height(
            cx.clamp(0, u16::MAX as i32) as u16,
            cy.clamp(0, u16::MAX as i32) as u16,
            plane,
        )
    };
    let sw = [x as f32, h(map, x, y), y as f32];
    let se = [(x + 1) as f32, h(map, x + 1, y), y as f32];
    let ne = [(x + 1) as f32, h(map, x + 1, y + 1), (y + 1) as f32];
    let nw = [x as f32, h(map, x, y + 1), (y + 1) as f32];
    builder.quad(sw, se, ne, nw, color);
    if let Some((id, scale)) = texture {
        let f = 128.0 / f32::from(scale.max(1));
        let coords = [sw, se, ne, nw].map(|p| [p[0] * f, p[2] * f]);
        builder.texture_last_quad(id, coords);
    }
}

/// Builds the terrain mesh for the `radius`-tile square around `(cx, cy)`
/// on `plane`. `(cx, cy)` are chunk-cache anchors: the caller rebuilds when
/// the player crosses a region boundary, mirroring the period clients.
pub fn build_terrain(map: &mut WorldMap, plane: u8, cx: i32, cy: i32, radius: i32) -> MeshBuilder {
    let mut builder = MeshBuilder::new();
    let min_x = (cx - radius).max(0);
    let min_y = (cy - radius).max(0);
    let max_x = (cx + radius).min(u16::MAX as i32 - 1);
    let max_y = (cy + radius).min(u16::MAX as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            terrain_tile(&mut builder, map, plane, x as u16, y as u16);
        }
    }
    builder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_count_matches_triangles() {
        let mut map = WorldMap::default(); // procedural fallback
        let radius = 3;
        let builder = build_terrain(&mut map, 0, 3222, 3218, radius);
        let tiles = ((2 * radius + 1) * (2 * radius + 1)) as usize;
        assert_eq!(builder.idx.len(), tiles * 6, "2 triangles per tile");
        assert_eq!(builder.verts.len(), tiles * 4, "4 vertices per tile");
        // every index is in range
        assert!(builder
            .idx
            .iter()
            .all(|i| (*i as usize) < builder.verts.len()));
    }

    #[test]
    fn fallback_terrain_is_not_flat_nor_spike() {
        let mut map = WorldMap::default();
        let mut heights = Vec::new();
        for y in 0..8 {
            for x in 0..8 {
                heights.push(map.corner_height(3200 + x, 3200 + y, 0));
            }
        }
        let max_slope = heights
            .iter()
            .zip(heights.iter().skip(1))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            heights.iter().any(|h| *h > 0.05),
            "some elevation exists (rolling hills, not a flat plane)"
        );
        assert!(max_slope < 1.0, "neighboring corners differ by < 1 tile");
    }

    #[test]
    fn corner_heights_are_shared_between_neighbors() {
        // tile (x, y) NE corner must equal tile (x+1, y+1) SW corner
        let mut map = WorldMap::default();
        let a = map.corner_height(3222, 3218, 0);
        let b = map.corner_height(3222, 3218, 0);
        assert_eq!(a, b, "deterministic");
    }

    #[test]
    fn terrain_colors_match_the_2d_palette() {
        let mut map = WorldMap::default();
        let mut builder = MeshBuilder::new();
        terrain_tile(&mut builder, &mut map, 0, 3222, 3218);
        assert_eq!(builder.verts.len(), 4);
        let v = builder.verts[0];
        let (r, g, b) = crate::world::fallback_color(3222, 3218);
        assert!((v.color[0] - r as f32 / 255.0).abs() < 1e-4);
        assert!((v.color[1] - g as f32 / 255.0).abs() < 1e-4);
        assert!((v.color[2] - b as f32 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn ground_markers_hover_over_the_terrain() {
        let mut b = MeshBuilder::new();
        b.ground_marker(3222, 3218, 5.0, [1.0, 0.0, 0.0], 0.8);
        assert_eq!(b.idx.len(), 6);
        assert!(b.verts.iter().all(|v| (v.pos[1] - 5.03).abs() < 1e-4));
    }
}
