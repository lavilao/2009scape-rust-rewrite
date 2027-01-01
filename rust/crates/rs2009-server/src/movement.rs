//! Movement: pathfinding (A* with corner clipping) over tile collision data.
//!
//! Collision comes from two sources, merged by [`TerrainMap`]:
//! * terrain (`mX_Y` files: water, cliffs, bridges) — blocked tiles
//! * objects (`lX_Y` locs: walls, corners, solid scenery) — wall bits per
//!   edge plus diagonal corner bits, using the upstream `ChunkFlags` layout
//!
//! The pass-all [`OpenWorldMap`] keeps cache-less installs playable.

use rs2009_db::saves::Position;
use rs2009_protocol::cache::LocEntry;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Wall bit layout (upstream `ChunkFlags.flagDoorObject`): a bit set on a
/// tile blocks stepping from that tile in the given direction. Diagonal bits
/// block the matching diagonal crossing.
pub mod wall {
    /// blocks stepping north (y+1)
    pub const NORTH: u8 = 0x2;
    /// blocks stepping east (x+1)
    pub const EAST: u8 = 0x8;
    /// blocks stepping south (y-1)
    pub const SOUTH: u8 = 0x20;
    /// blocks stepping west (x-1)
    pub const WEST: u8 = 0x80;
    /// blocks the diagonal crossing to the north-west
    pub const NORTH_WEST: u8 = 0x1;
    /// blocks the diagonal crossing to the north-east
    pub const NORTH_EAST: u8 = 0x4;
    /// blocks the diagonal crossing to the south-east
    pub const SOUTH_EAST: u8 = 0x10;
    /// blocks the diagonal crossing to the south-west
    pub const SOUTH_WEST: u8 = 0x40;
}

/// Per-tile collision flags.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TileFlags {
    /// Terrain-blocked (water, cliff) or solid object.
    pub blocked: bool,
    /// Wall bits (see [`wall`]); zero when unobstructed.
    pub walls: u8,
}

impl TileFlags {
    /// Legacy helper: any reason not to enter this tile at all.
    pub fn blocks_entry(&self) -> bool {
        self.blocked
    }
}

/// Tile-collision source.
pub trait TileMap: Send + Sync {
    fn flags(&self, x: u16, y: u16, plane: u8) -> TileFlags;
}

/// Pass-all map (no obstacles) — the offline default until map data lands.
#[derive(Debug, Default, Clone, Copy)]
pub struct OpenWorldMap;

impl TileMap for OpenWorldMap {
    fn flags(&self, _x: u16, _y: u16, _plane: u8) -> TileFlags {
        TileFlags::default()
    }
}

/// Collision from the real 530 cache: terrain chunks plus loc-derived walls.
///
/// Chunks (64x64 map squares) load lazily; a chunk merges the `mX_Y`
/// terrain blocking with the `lX_Y` loc wall bits. Unloaded squares cannot be used as shortcuts.
pub struct TerrainMap {
    cache: rs2009_protocol::cache::DiskCache,
    definitions: HashMap<u16, HashMap<u16, Footprint>>,
    spill: std::collections::HashSet<(u16, u16, u8)>,
    chunks: std::collections::HashMap<(i32, i32), Option<ChunkCollisions>>,
}

#[derive(Clone, Copy)]
struct Footprint {
    width: u8,
    length: u8,
    solid: bool,
    floor: bool,
}

/// Merged collision grid for one 64x64 map square.
struct ChunkCollisions {
    /// `[plane][x][y]` blocked tiles (terrain + solid locs).
    blocked: Vec<Vec<Vec<bool>>>,
    /// `[plane][x][y]` wall bits.
    walls: Vec<Vec<Vec<u8>>>,
}

impl ChunkCollisions {
    fn build(
        terrain: Option<&rs2009_protocol::cache::TerrainChunk>,
        locs: &[LocEntry],
        mut definition: impl FnMut(u16) -> Option<Footprint>,
        mut spill: impl FnMut(usize, usize, u8),
    ) -> Self {
        let mut blocked = vec![vec![vec![false; 64]; 64]; 4];
        let mut walls = vec![vec![vec![0u8; 64]; 64]; 4];
        if let Some(terrain) = terrain {
            for plane in 0..4usize {
                for x in 0..64usize {
                    for y in 0..64usize {
                        blocked[plane][x][y] = !terrain.is_walkable(x, y, plane as u8);
                    }
                }
            }
        }
        for loc in locs {
            let (x, y, plane) = (loc.x as usize, loc.y as usize, loc.plane as usize);
            if plane > 3 || x >= 64 || y >= 64 {
                continue;
            }
            let def = definition(loc.obj_id).unwrap_or(Footprint {
                width: 1,
                length: 1,
                solid: true,
                floor: false,
            });
            if !def.solid {
                continue;
            }
            let plane = if terrain.is_some_and(|t| t.tiles[1][x][y].bridge()) {
                let Some(lower) = plane.checked_sub(1) else {
                    continue;
                };
                lower
            } else {
                plane
            };
            match loc.loc_type {
                // walls and corners: set bits on both tiles sharing the edge
                0..=3 => {
                    let (fx, fy) = (x as i32, y as i32);
                    let bit = |w: &mut u8, b: u8| *w |= b;
                    match (loc.loc_type, loc.rotation) {
                        (0, 0) => {
                            bit(&mut walls[plane][x][y], wall::WEST);
                            if fx - 1 >= 0 {
                                bit(&mut walls[plane][(fx - 1) as usize][y], wall::EAST);
                            }
                        }
                        (0, 1) => {
                            bit(&mut walls[plane][x][y], wall::NORTH);
                            if fy + 1 < 64 {
                                bit(&mut walls[plane][x][(fy + 1) as usize], wall::SOUTH);
                            }
                        }
                        (0, 2) => {
                            bit(&mut walls[plane][x][y], wall::EAST);
                            if fx + 1 < 64 {
                                bit(&mut walls[plane][(fx + 1) as usize][y], wall::WEST);
                            }
                        }
                        (0, 3) => {
                            bit(&mut walls[plane][x][y], wall::SOUTH);
                            if fy - 1 >= 0 {
                                bit(&mut walls[plane][x][(fy - 1) as usize], wall::NORTH);
                            }
                        }
                        (1 | 3, 0) => {
                            bit(&mut walls[plane][x][y], wall::NORTH_WEST);
                            if fx - 1 >= 0 && fy + 1 < 64 {
                                bit(
                                    &mut walls[plane][(fx - 1) as usize][(fy + 1) as usize],
                                    wall::SOUTH_EAST,
                                );
                            }
                        }
                        (1 | 3, 1) => {
                            bit(&mut walls[plane][x][y], wall::NORTH_EAST);
                            if fx + 1 < 64 && fy + 1 < 64 {
                                bit(
                                    &mut walls[plane][(fx + 1) as usize][(fy + 1) as usize],
                                    wall::SOUTH_WEST,
                                );
                            }
                        }
                        (1 | 3, 2) => {
                            bit(&mut walls[plane][x][y], wall::SOUTH_EAST);
                            if fx + 1 < 64 && fy - 1 >= 0 {
                                bit(
                                    &mut walls[plane][(fx + 1) as usize][(fy - 1) as usize],
                                    wall::NORTH_WEST,
                                );
                            }
                        }
                        (1 | 3, 3) => {
                            bit(&mut walls[plane][x][y], wall::SOUTH_WEST);
                            if fx - 1 >= 0 && fy - 1 >= 0 {
                                bit(
                                    &mut walls[plane][(fx - 1) as usize][(fy - 1) as usize],
                                    wall::NORTH_EAST,
                                );
                            }
                        }
                        // T-junctions: two orthogonal walls at once
                        (2, 0) => {
                            bit(&mut walls[plane][x][y], wall::WEST | wall::NORTH);
                            if fx - 1 >= 0 {
                                bit(&mut walls[plane][(fx - 1) as usize][y], wall::EAST);
                            }
                            if fy + 1 < 64 {
                                bit(&mut walls[plane][x][(fy + 1) as usize], wall::SOUTH);
                            }
                        }
                        (2, 1) => {
                            bit(&mut walls[plane][x][y], wall::NORTH | wall::EAST);
                            if fy + 1 < 64 {
                                bit(&mut walls[plane][x][(fy + 1) as usize], wall::SOUTH);
                            }
                            if fx + 1 < 64 {
                                bit(&mut walls[plane][(fx + 1) as usize][y], wall::WEST);
                            }
                        }
                        (2, 2) => {
                            bit(&mut walls[plane][x][y], wall::EAST | wall::SOUTH);
                            if fx + 1 < 64 {
                                bit(&mut walls[plane][(fx + 1) as usize][y], wall::WEST);
                            }
                            if fy - 1 >= 0 {
                                bit(&mut walls[plane][x][(fy - 1) as usize], wall::NORTH);
                            }
                        }
                        (2, 3) => {
                            bit(&mut walls[plane][x][y], wall::SOUTH | wall::WEST);
                            if fy - 1 >= 0 {
                                bit(&mut walls[plane][x][(fy - 1) as usize], wall::NORTH);
                            }
                            if fx - 1 >= 0 {
                                bit(&mut walls[plane][(fx - 1) as usize][y], wall::EAST);
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                9..=21 => {
                    let (w, h) = if loc.rotation & 1 == 0 {
                        (def.width, def.length)
                    } else {
                        (def.length, def.width)
                    };
                    for tx in x..x + usize::from(w.max(1)) {
                        for ty in y..y + usize::from(h.max(1)) {
                            if tx < 64 && ty < 64 {
                                blocked[plane][tx][ty] = true;
                            } else {
                                spill(tx, ty, plane as u8);
                            }
                        }
                    }
                }
                22 if def.floor => blocked[plane][x][y] = true,
                _ => {}
            }
        }
        Self { blocked, walls }
    }
}

impl TerrainMap {
    /// Whether movement has loaded and decoded this base scenery footprint.
    /// Call after `ensure_chunk`; false means that placement would use fallback.
    pub fn has_decoded_loc_definition(&self, id: u16) -> bool {
        self.definitions
            .get(&(id >> 8))
            .is_some_and(|group| group.contains_key(&(id & 255)))
    }

    #[cfg(test)]
    pub(crate) fn open_test_region(dir: &std::path::Path, center: Position) -> Self {
        let mut map = Self::open(dir).unwrap();
        for x in i32::from(center.x / 64) - 1..=i32::from(center.x / 64) + 1 {
            for y in i32::from(center.y / 64) - 1..=i32::from(center.y / 64) + 1 {
                map.chunks.insert(
                    (x, y),
                    Some(ChunkCollisions::build(None, &[], |_| None, |_, _, _| {})),
                );
            }
        }
        map
    }

    pub fn open(dir: &std::path::Path) -> Option<Self> {
        let cache = rs2009_protocol::cache::DiskCache::open_optional(dir)?;
        tracing::info!(dir = %dir.display(), "terrain + loc collisions enabled from cache");
        Some(Self {
            cache,
            definitions: HashMap::new(),
            spill: Default::default(),
            chunks: std::collections::HashMap::new(),
        })
    }

    /// Load the squares in reach of a local click, including space for a detour.
    pub fn prepare_route(&mut self, from: Position, to: Position) {
        for point in [from, to] {
            let cx = i32::from(point.x / 64);
            let cy = i32::from(point.y / 64);
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    self.ensure_chunk(x, y);
                }
            }
        }
    }

    /// Loads a 64x64 chunk on demand.
    pub fn ensure_chunk(&mut self, chunk_x: i32, chunk_y: i32) {
        if self.chunks.contains_key(&(chunk_x, chunk_y)) {
            return;
        }
        let chunk = match self.cache.terrain_chunk(chunk_x, chunk_y) {
            Ok(Some(terrain)) => {
                let locs = match self.cache.locs_chunk(chunk_x, chunk_y) {
                    Ok(locs) => locs.unwrap_or_default(),
                    Err(err) => {
                        tracing::warn!(error=%err,chunk_x,chunk_y,"unreadable scenery, blocking map square");
                        self.chunks.insert((chunk_x, chunk_y), None);
                        return;
                    }
                };
                let cache = &self.cache;
                let defs = &mut self.definitions;
                let spill = &mut self.spill;
                Some(ChunkCollisions::build(
                    Some(&terrain),
                    &locs,
                    |id| {
                        // One archive contains up to 256 definitions. Decode it only once.
                        defs.entry(id >> 8)
                            .or_insert_with(|| {
                                use rs2009_protocol::model::{decode_loc_def, LOC_DEF_INDEX};
                                cache
                                    .group_files(LOC_DEF_INDEX, id >> 8)
                                    .unwrap_or_default()
                                    .into_iter()
                                    .filter_map(|(sub, bytes)| {
                                        let d = decode_loc_def(&bytes).ok()?;
                                        Some((
                                            sub,
                                            Footprint {
                                                width: d.size_x,
                                                length: d.size_y,
                                                solid: d.solid,
                                                floor: d.blocks_floor,
                                            },
                                        ))
                                    })
                                    .collect()
                            })
                            .get(&(id & 255))
                            .copied()
                    },
                    |x, y, p| {
                        spill.insert((
                            (chunk_x * 64 + x as i32) as u16,
                            (chunk_y * 64 + y as i32) as u16,
                            p,
                        ));
                    },
                ))
            }
            Ok(None) => None,
            Err(err) => {
                tracing::warn!(error = %err, chunk_x, chunk_y, "terrain chunk failed");
                None
            }
        };
        self.chunks.insert((chunk_x, chunk_y), chunk);
    }

    fn chunk_flags(&self, x: u16, y: u16, plane: u8) -> TileFlags {
        let chunk_x = (x / 64) as i32;
        let chunk_y = (y / 64) as i32;
        let Some(Some(chunk)) = self.chunks.get(&(chunk_x, chunk_y)) else {
            return TileFlags {
                blocked: true,
                walls: 0,
            };
        };
        let (lx, ly) = ((x % 64) as usize, (y % 64) as usize);
        TileFlags {
            blocked: chunk.blocked[plane as usize][lx][ly] || self.spill.contains(&(x, y, plane)),
            walls: chunk.walls[plane as usize][lx][ly],
        }
    }

    /// Warm-up: loads the chunks under the spawn area and the NPC spawns so
    /// early movement is collision-checked immediately.
    pub fn preload_around(
        &mut self,
        npcs: &[crate::world::LiveNpc],
        spawn: rs2009_db::saves::Position,
    ) {
        let cx = (spawn.x / 64) as i32;
        let cy = (spawn.y / 64) as i32;
        for dx in -1..=1 {
            for dy in -1..=1 {
                self.ensure_chunk(cx + dx, cy + dy);
            }
        }
        // Only warm the chunks around the spawn plus the NPCs that sit
        // within a few chunks of it; the full spawn population spans the
        // whole map and loading every chunk up front exhausts memory.
        let spawn_cx = (spawn.x / 64) as i32;
        let spawn_cy = (spawn.y / 64) as i32;
        for npc in npcs {
            let (cx, cy) = ((npc.position.x / 64) as i32, (npc.position.y / 64) as i32);
            if (cx - spawn_cx).abs() <= 4 && (cy - spawn_cy).abs() <= 4 {
                self.ensure_chunk(cx, cy);
            }
        }
    }

    /// Sets or clears the wall bits one loc (types 0..=3) contributes at
    /// tile (x, y) — the inverse of the `ChunkCollisions::build` geometry,
    /// used to open and re-close doors (issue #45).
    pub fn set_loc_wall(
        &mut self,
        x: u16,
        y: u16,
        plane: u8,
        loc_type: u8,
        rotation: u8,
        set: bool,
    ) {
        let (chunk_x, chunk_y) = ((x / 64) as i32, (y / 64) as i32);
        self.ensure_chunk(chunk_x, chunk_y);
        let Some(Some(chunk)) = self.chunks.get_mut(&(chunk_x, chunk_y)) else {
            return;
        };
        let pl = plane as usize;
        let (lx, ly) = ((x % 64) as usize, (y % 64) as usize);
        if pl > 3 || lx >= 64 || ly >= 64 {
            return;
        }
        // (dx, dy, bits) contributions of the loc, mirroring build()
        let contributions: [(i8, i8, u8); 3] = match (loc_type, rotation) {
            (0, 0) => [(0, 0, wall::WEST), (-1, 0, wall::EAST), (0, 0, 0)],
            (0, 1) => [(0, 0, wall::NORTH), (0, 1, wall::SOUTH), (0, 0, 0)],
            (0, 2) => [(0, 0, wall::EAST), (1, 0, wall::WEST), (0, 0, 0)],
            (0, 3) => [(0, 0, wall::SOUTH), (0, -1, wall::NORTH), (0, 0, 0)],
            (1 | 3, 0) => [
                (0, 0, wall::NORTH_WEST),
                (-1, 1, wall::SOUTH_EAST),
                (0, 0, 0),
            ],
            (1 | 3, 1) => [
                (0, 0, wall::NORTH_EAST),
                (1, 1, wall::SOUTH_WEST),
                (0, 0, 0),
            ],
            (1 | 3, 2) => [
                (0, 0, wall::SOUTH_EAST),
                (1, -1, wall::NORTH_WEST),
                (0, 0, 0),
            ],
            (1 | 3, 3) => [
                (0, 0, wall::SOUTH_WEST),
                (-1, -1, wall::NORTH_EAST),
                (0, 0, 0),
            ],
            _ => return,
        };
        for (dx, dy, bits) in contributions {
            if bits == 0 {
                continue;
            }
            let tx = lx as i32 + dx as i32;
            let ty = ly as i32 + dy as i32;
            if (0..64).contains(&tx) && (0..64).contains(&ty) {
                let slot = &mut chunk.walls[pl][tx as usize][ty as usize];
                if set {
                    *slot |= bits;
                } else {
                    *slot &= !bits;
                }
            }
        }
    }

    /// The chunk coordinates currently loaded (door seeding scans these).
    pub fn loaded_chunks(&self) -> Vec<(i32, i32)> {
        self.chunks.keys().copied().collect()
    }

    /// Reads the locs of a chunk (public door seeding helper).
    pub fn locs_chunk_public(
        &self,
        chunk_x: i32,
        chunk_y: i32,
    ) -> Result<Option<Vec<rs2009_protocol::cache::LocEntry>>, String> {
        self.cache
            .locs_chunk(chunk_x, chunk_y)
            .map_err(|e| e.to_string())
    }

    /// Finds the loc entry of `obj_id` at tile (x, y, plane) in its chunk
    /// (door lookups: original shape + rotation).
    pub fn loc_at(
        &self,
        x: u16,
        y: u16,
        plane: u8,
        obj_id: u16,
    ) -> Option<rs2009_protocol::cache::LocEntry> {
        let (chunk_x, chunk_y) = ((x / 64) as i32, (y / 64) as i32);
        let locs = self
            .cache
            .locs_chunk(chunk_x, chunk_y)
            .ok()
            .flatten()
            .unwrap_or_default();
        locs.into_iter().find(|l| {
            l.obj_id == obj_id
                && l.plane == plane
                && chunk_x * 64 + l.x as i32 == x as i32
                && chunk_y * 64 + l.y as i32 == y as i32
        })
    }
}

impl TileMap for TerrainMap {
    fn flags(&self, x: u16, y: u16, plane: u8) -> TileFlags {
        self.chunk_flags(x, y, plane)
    }
}

/// Whether one step from `from` to `to` (adjacent tiles) is legal, honouring
/// wall bits and the corner-clipping rule (a diagonal step needs both
/// orthogonal neighbours passable and no diagonal wall).
pub fn step_allowed(map: &dyn TileMap, from: Position, to: Position) -> bool {
    if from.plane != to.plane {
        return false;
    }
    let dx = to.x as i32 - from.x as i32;
    let dy = to.y as i32 - from.y as i32;
    if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dy) || (dx == 0 && dy == 0) {
        return false; // only single steps
    }
    let target = map.flags(to.x, to.y, to.plane);
    !target.blocked && crossing_clear(map, from, to)
}

// Interaction can end next to solid scenery, but never through a wall.
pub(crate) fn crossing_clear(map: &dyn TileMap, from: Position, to: Position) -> bool {
    if from.plane != to.plane {
        return false;
    }
    let dx = i32::from(to.x) - i32::from(from.x);
    let dy = i32::from(to.y) - i32::from(from.y);
    let here = map.flags(from.x, from.y, from.plane);
    let target = map.flags(to.x, to.y, to.plane);
    let (out, incoming) = match (dx, dy) {
        (1, 0) => (wall::EAST, wall::WEST),
        (-1, 0) => (wall::WEST, wall::EAST),
        (0, 1) => (wall::NORTH, wall::SOUTH),
        (0, -1) => (wall::SOUTH, wall::NORTH),
        (1, 1) => (wall::NORTH_EAST, wall::SOUTH_WEST),
        (-1, 1) => (wall::NORTH_WEST, wall::SOUTH_EAST),
        (1, -1) => (wall::SOUTH_EAST, wall::NORTH_WEST),
        (-1, -1) => (wall::SOUTH_WEST, wall::NORTH_EAST),
        (0, 0) => return true,
        _ => return false,
    };
    if here.walls & out != 0 || target.walls & incoming != 0 {
        return false;
    }
    if dx != 0 && dy != 0 {
        for side in [Position { x: to.x, ..from }, Position { y: to.y, ..from }] {
            if !step_allowed(map, from, side) || !crossing_clear(map, side, to) {
                return false;
            }
        }
    }
    true
}

/// An A* search node (min-heap ordered by `f`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Node {
    f: u32,
    g: u32,
    x: i32,
    y: i32,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .f
            .cmp(&self.f)
            .then_with(|| self.g.cmp(&other.g))
            .then_with(|| (self.x, self.y).cmp(&(other.x, other.y)))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// A* pathfinding over any [`TileMap`]. Returns the steps (excluding the
/// start tile) or None when the goal is unreachable / too far away.
///
/// `limit` caps expanded nodes so a click across the map cannot stall the
/// tick loop; beyond the limit the walk is treated as unreachable.
pub fn find_path(
    map: &dyn TileMap,
    from: Position,
    to: Position,
    limit: usize,
) -> Option<Vec<Position>> {
    search(map, from, to, limit, Goal::Exact)
}

pub fn approach(map: &dyn TileMap, from: Position, to: Position) -> Option<Vec<Position>> {
    search(map, from, to, 4000, Goal::Adjacent)
}

enum Goal {
    Exact,
    Adjacent,
    Door(Position),
}

/// A closed door can be opened from either endpoint of its blocked edge.
pub fn approach_door(
    map: &dyn TileMap,
    from: Position,
    to: Position,
    rotation: u8,
) -> Option<Vec<Position>> {
    let (dx, dy) = [(-1, 0), (0, 1), (1, 0), (0, -1)][usize::from(rotation & 3)];
    let other = Position {
        x: to.x.checked_add_signed(dx)?,
        y: to.y.checked_add_signed(dy)?,
        ..to
    };
    search(map, from, to, 4000, Goal::Door(other))
}

fn search(
    map: &dyn TileMap,
    from: Position,
    to: Position,
    limit: usize,
    goal: Goal,
) -> Option<Vec<Position>> {
    let adjacent = !matches!(goal, Goal::Exact);
    if from == to {
        return Some(Vec::new());
    }
    if from.plane != to.plane {
        return None;
    }
    if !adjacent && map.flags(to.x, to.y, to.plane).blocked {
        return None; // clicked a wall/water tile
    }
    let (sx, sy, gx, gy, plane) = (
        from.x as i32,
        from.y as i32,
        to.x as i32,
        to.y as i32,
        from.plane,
    );
    let heuristic = |x: i32, y: i32| -> u32 {
        let dx = x.abs_diff(gx).saturating_sub(u32::from(adjacent));
        let dy = y.abs_diff(gy).saturating_sub(u32::from(adjacent));
        dx.max(dy) * 10 + dx.min(dy) * 4
    };
    let mut open = BinaryHeap::new();
    let mut g_score: HashMap<(i32, i32), u32> = HashMap::new();
    let mut parent: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    g_score.insert((sx, sy), 0);
    open.push(Node {
        f: heuristic(sx, sy),
        g: 0,
        x: sx,
        y: sy,
    });
    let mut expanded = 0usize;
    while let Some(Node { g, x, y, .. }) = open.pop() {
        // skip stale queue entries
        if g > *g_score.get(&(x, y)).unwrap_or(&u32::MAX) {
            continue;
        }
        if expanded >= limit {
            return None;
        }
        expanded += 1;
        if (x, y) == (gx, gy)
            || matches!(goal, Goal::Door(other) if (x, y) == (i32::from(other.x), i32::from(other.y)))
            || (matches!(goal, Goal::Adjacent)
                && heuristic(x, y) == 0
                && crossing_clear(
                    map,
                    Position {
                        x: x as u16,
                        y: y as u16,
                        plane,
                    },
                    to,
                ))
        {
            // walk parents back to the start
            let mut path = Vec::new();
            let mut cur = (x, y);
            while let Some(&p) = parent.get(&cur) {
                path.push(Position {
                    x: cur.0 as u16,
                    y: cur.1 as u16,
                    plane,
                });
                cur = p;
            }
            path.reverse();
            return Some(path);
        }
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if !(0..=30_000).contains(&nx) || !(0..=30_000).contains(&ny) {
                    continue;
                }
                let step = Position {
                    x: nx as u16,
                    y: ny as u16,
                    plane,
                };
                if !step_allowed(
                    map,
                    Position {
                        x: x as u16,
                        y: y as u16,
                        plane,
                    },
                    step,
                ) {
                    continue;
                }
                let cost = if dx != 0 && dy != 0 { 14 } else { 10 };
                let next_g = g + cost;
                let key = (nx, ny);
                if next_g < *g_score.get(&key).unwrap_or(&u32::MAX) {
                    g_score.insert(key, next_g);
                    parent.insert(key, (x, y));
                    open.push(Node {
                        f: next_g + heuristic(nx, ny),
                        g: next_g,
                        x: nx,
                        y: ny,
                    });
                }
            }
        }
    }
    None
}

/// A queued destination (single-step queue; client sends walk/run targets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovementQueue {
    steps: Vec<Position>,
    pub running: bool,
}

impl Default for MovementQueue {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            running: false,
        }
    }
}

impl MovementQueue {
    /// Queues the next step adjacent to `from` in the direction of `target`.
    /// Returns the queued step, or None when already at the target.
    pub fn queue_step_towards(&mut self, from: Position, target: Position) -> Option<Position> {
        if from == target {
            return None;
        }
        let dx = (target.x as i32 - from.x as i32).clamp(-1, 1);
        let dy = (target.y as i32 - from.y as i32).clamp(-1, 1);
        let next = Position {
            x: (from.x as i32 + dx) as u16,
            y: (from.y as i32 + dy) as u16,
            plane: from.plane,
        };
        self.steps.push(next);
        Some(next)
    }

    /// Pops the next step; returns None when the queue is empty.
    pub fn pop_step(&mut self) -> Option<Position> {
        if self.steps.is_empty() {
            return None;
        }
        Some(self.steps.remove(0))
    }

    pub fn clear(&mut self) {
        self.steps.clear();
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// Applies a step if the map allows it. Returns the new position.
pub fn apply_step(map: &dyn TileMap, current: Position, step: Position) -> Position {
    if step_allowed(map, current, step) {
        step
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queues_adjacent_steps() {
        let mut q = MovementQueue::default();
        let from = Position {
            x: 3222,
            y: 3218,
            plane: 0,
        };
        let target = Position {
            x: 3232,
            y: 3220,
            plane: 0,
        };
        let first = q.queue_step_towards(from, target).unwrap();
        assert_eq!(
            first,
            Position {
                x: 3223,
                y: 3219,
                plane: 0
            }
        );
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn no_step_when_at_target() {
        let mut q = MovementQueue::default();
        let p = Position {
            x: 3222,
            y: 3218,
            plane: 0,
        };
        assert!(q.queue_step_towards(p, p).is_none());
    }

    #[test]
    fn pop_drains_queue() {
        let mut q = MovementQueue::default();
        let from = Position {
            x: 0,
            y: 0,
            plane: 0,
        };
        q.queue_step_towards(
            from,
            Position {
                x: 5,
                y: 0,
                plane: 0,
            },
        );
        q.queue_step_towards(
            Position {
                x: 1,
                y: 0,
                plane: 0,
            },
            Position {
                x: 5,
                y: 0,
                plane: 0,
            },
        );
        assert_eq!(q.len(), 2);
        assert!(q.pop_step().is_some());
        assert!(q.pop_step().is_some());
        assert!(q.pop_step().is_none());
    }

    struct BlockedAt3223Map;
    impl TileMap for BlockedAt3223Map {
        fn flags(&self, x: u16, _y: u16, _p: u8) -> TileFlags {
            if x == 3223 {
                TileFlags {
                    blocked: true,
                    walls: 0,
                }
            } else {
                TileFlags::default()
            }
        }
    }

    #[test]
    fn blocked_tile_rejects_step() {
        let map = BlockedAt3223Map;
        let current = Position {
            x: 3222,
            y: 3218,
            plane: 0,
        };
        let blocked = Position {
            x: 3223,
            y: 3218,
            plane: 0,
        };
        let result = apply_step(&map, current, blocked);
        assert_eq!(result, current, "blocked step keeps player in place");
        let open = Position {
            x: 3221,
            y: 3218,
            plane: 0,
        };
        let result = apply_step(&map, current, open);
        assert_eq!(result, open);
    }

    #[test]
    fn open_world_passes_adjacent_steps() {
        let map = OpenWorldMap;
        let current = Position {
            x: 0,
            y: 0,
            plane: 0,
        };
        let adjacent = Position {
            x: 1,
            y: 1,
            plane: 0,
        };
        assert_eq!(apply_step(&map, current, adjacent), adjacent);
        // non-adjacent jumps are rejected (single steps only)
        let far = Position {
            x: 9999,
            y: 9999,
            plane: 0,
        };
        assert_eq!(apply_step(&map, current, far), current);
    }

    // ---- wall + pathfinding tests -------------------------------------------

    /// A map with a full vertical wall at x=5 (y 0..=10) with a gate at y=5.
    struct WallMap {
        gate_y: i32,
    }

    impl TileMap for WallMap {
        fn flags(&self, x: u16, y: u16, _p: u8) -> TileFlags {
            let (x, y) = (x as i32, y as i32);
            if x == 5 && y != self.gate_y {
                TileFlags {
                    blocked: true,
                    walls: 0,
                }
            } else {
                TileFlags::default()
            }
        }
    }

    fn pos(x: i32, y: i32) -> Position {
        Position {
            x: x as u16,
            y: y as u16,
            plane: 0,
        }
    }

    #[test]
    fn path_routes_around_a_wall() {
        let map = WallMap { gate_y: 5 };
        // from (2,2) to (8,2): the wall at x=5 blocks everything but y=5
        let path = find_path(&map, pos(2, 2), pos(8, 2), 10_000).expect("path exists");
        assert_eq!(path.last(), Some(&pos(8, 2)));
        // no step crosses a blocked tile
        let mut cur = pos(2, 2);
        for step in &path {
            assert!(step_allowed(&map, cur, *step), "step {cur:?} -> {step:?}");
            cur = *step;
        }
        assert_eq!(cur, pos(8, 2));
    }

    #[test]
    fn path_returns_none_for_unreachable() {
        // a wall with no gate: x=5 blocked for all y
        struct Solid;
        impl TileMap for Solid {
            fn flags(&self, x: u16, _y: u16, _p: u8) -> TileFlags {
                if x == 5 {
                    TileFlags {
                        blocked: true,
                        walls: 0,
                    }
                } else {
                    TileFlags::default()
                }
            }
        }
        assert!(find_path(&Solid, pos(2, 2), pos(8, 2), 10_000).is_none());
    }

    #[test]
    fn path_refuses_blocked_target() {
        let map = WallMap { gate_y: 5 };
        assert!(find_path(&map, pos(2, 2), pos(5, 3), 10_000).is_none());
    }

    #[test]
    fn path_limit_stops_huge_searches() {
        // an open world 20000 tiles away: the node limit must kick in
        let map = OpenWorldMap;
        assert!(find_path(&map, pos(1000, 1000), pos(25000, 25000), 500).is_none());
    }

    /// Wall bits on the tile's east edge block crossing; the neighbour's
    /// west bit blocks crossing back.
    #[test]
    fn far_edge_of_a_corner_blocks_diagonal_and_chase() {
        struct Wall;
        impl TileMap for Wall {
            fn flags(&self, x: u16, y: u16, _: u8) -> TileFlags {
                TileFlags {
                    blocked: (x, y) == (12, 11),
                    walls: if (x, y) == (11, 11) { wall::SOUTH } else { 0 },
                }
            }
        }
        assert!(!step_allowed(&Wall, pos(10, 10), pos(11, 11)));
        assert!(!step_allowed(&Wall, pos(11, 11), pos(10, 10)));
        let route = approach(&Wall, pos(10, 10), pos(12, 11)).unwrap();
        assert!(route.len() >= 2);
        let mut prev = pos(10, 10);
        for next in route {
            assert!(step_allowed(&Wall, prev, next));
            prev = next;
        }
        assert!(crossing_clear(&Wall, prev, pos(12, 11)));
    }

    #[test]
    fn rotated_scenery_and_walkable_decorations() {
        let loc = LocEntry {
            obj_id: 1,
            x: 12,
            y: 3,
            plane: 0,
            loc_type: 11,
            rotation: 1,
        };
        let locs = [
            loc,
            LocEntry {
                x: 9,
                loc_type: 4,
                ..loc
            },
            LocEntry {
                x: 8,
                obj_id: 2,
                ..loc
            },
            LocEntry { x: 63, ..loc },
        ];
        let mut outside = Vec::new();
        let grid = ChunkCollisions::build(
            None,
            &locs,
            |id| {
                Some(Footprint {
                    width: 3,
                    length: 2,
                    solid: id == 1,
                    floor: false,
                })
            },
            |x, y, z| outside.push((x, y, z)),
        );
        assert!(grid.blocked[0][13][5]);
        assert!(!grid.blocked[0][14][3]);
        assert!(!grid.blocked[0][9][3]);
        assert!(!grid.blocked[0][8][3]);
        assert_eq!(outside, [(64, 3, 0), (64, 4, 0), (64, 5, 0)]);
    }

    #[test]
    fn wall_bits_block_crossing() {
        struct EastWall;
        impl TileMap for EastWall {
            fn flags(&self, x: u16, _y: u16, _p: u8) -> TileFlags {
                if x == 10 {
                    TileFlags {
                        blocked: false,
                        walls: wall::EAST,
                    }
                } else {
                    TileFlags::default()
                }
            }
        }
        let map = EastWall;
        // stepping east from x=10 is blocked
        assert!(!step_allowed(&map, pos(10, 10), pos(11, 10)));
        // A chunk boundary may store the wall on only one side.
        assert!(!step_allowed(&map, pos(11, 10), pos(10, 10)));
        // other directions from x=10 are fine
        assert!(step_allowed(&map, pos(10, 10), pos(10, 11)));
        assert!(step_allowed(&map, pos(10, 10), pos(10, 9)));
    }

    /// Diagonal corner clipping: a diagonal step is illegal when either
    /// orthogonal neighbour is blocked.
    #[test]
    fn diagonal_steps_need_both_neighbours_open() {
        struct CornerWall;
        impl TileMap for CornerWall {
            fn flags(&self, _x: u16, y: u16, _p: u8) -> TileFlags {
                if y == 11 {
                    // a horizontal wall along y=11
                    TileFlags {
                        blocked: true,
                        walls: 0,
                    }
                } else {
                    TileFlags::default()
                }
            }
        }
        let map = CornerWall;
        // from (10,10) diagonal to (11,11): orthogonal neighbour (10,11) is
        // blocked, so the diagonal must be refused even though the target is open
        assert!(!step_allowed(&map, pos(10, 10), pos(11, 11)));
        // straight steps north stay fine
        assert!(step_allowed(&map, pos(10, 10), pos(10, 9)));
    }

    /// Diagonal wall bits block the diagonal crossing.
    #[test]
    fn diagonal_wall_bits_block_diagonal() {
        struct DiagWall;
        impl TileMap for DiagWall {
            fn flags(&self, x: u16, y: u16, _p: u8) -> TileFlags {
                if x == 10 && y == 10 {
                    TileFlags {
                        blocked: false,
                        walls: wall::NORTH_EAST,
                    }
                } else {
                    TileFlags::default()
                }
            }
        }
        let map = DiagWall;
        // NE crossing from (10,10) is blocked by the local bit
        assert!(!step_allowed(&map, pos(10, 10), pos(11, 11)));
        // the mirrored bit on the target blocks the crossing back
        struct DiagWallTarget;
        impl TileMap for DiagWallTarget {
            fn flags(&self, x: u16, y: u16, _p: u8) -> TileFlags {
                if x == 11 && y == 11 {
                    TileFlags {
                        blocked: false,
                        walls: wall::SOUTH_WEST,
                    }
                } else {
                    TileFlags::default()
                }
            }
        }
        assert!(!step_allowed(&DiagWallTarget, pos(10, 10), pos(11, 11)));
        // other diagonals are unaffected
        assert!(step_allowed(&map, pos(10, 10), pos(11, 9)));
    }

    /// End-to-end against the real 530 cache when present locally (ignored
    /// otherwise). Run with:
    /// `RS2009_CACHE_DIR=... cargo test -p rs2009-server -- --ignored`
    #[test]
    #[ignore]
    fn real_cache_lumbridge_walls_block_and_path_routes_around() {
        let dir = std::env::var("RS2009_CACHE_DIR")
            .unwrap_or_else(|_| "/home/z/my-project/realcache".to_string());
        let Some(mut map) = TerrainMap::open(std::path::Path::new(&dir)) else {
            eprintln!("cache not present; skipping");
            return;
        };
        map.ensure_chunk(50, 50);
        let pos = |x: u16, y: u16| Position { x, y, plane: 0 };
        // 1) real locs must produce wall bits around Lumbridge castle
        let wall_tiles = (3200..3264)
            .flat_map(|x| (3200..3264).map(move |y| (x, y)))
            .filter(|&(x, y)| map.flags(x, y, 0).walls != 0)
            .count();
        assert!(wall_tiles > 500, "expected castle walls, got {wall_tiles}");
        // 2) some straight crossings must be blocked by walls
        let blocked_crossings = (3200..3264)
            .flat_map(|x| (3200..3264).map(move |y| (x, y)))
            .filter(|&(x, y)| !step_allowed(&map, pos(x, y), pos(x + 1, y)))
            .count();
        assert!(blocked_crossings > 100, "walls block crossings");
        // 3) a long walk across Lumbridge paths around every obstacle
        let path =
            find_path(&map, pos(3222, 3218), pos(3256, 3246), 8000).expect("Lumbridge is walkable");
        assert_eq!(path.last(), Some(&pos(3256, 3246)));
        let mut cur = pos(3222, 3218);
        for step in &path {
            assert!(step_allowed(&map, cur, *step), "illegal step in path");
            cur = *step;
        }
        assert_eq!(cur, pos(3256, 3246));
    }

    #[test]
    fn straight_path_is_short() {
        let map = OpenWorldMap;
        let path = find_path(&map, pos(3222, 3218), pos(3232, 3218), 10_000).unwrap();
        assert_eq!(path.len(), 10);
    }
}
