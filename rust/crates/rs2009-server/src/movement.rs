//! Movement: walking/running queue with tile-flag hooks.
//!
//! Upstream uses a tile-flag map (blocked tiles, walls). The full map
//! definitions land with the map system; for now the movement queue works
//! on any `TileFlags` implementor, with a pass-all default so headless
//! clients can move around Lumbridge freely.

use rs2009_db::saves::Position;

/// Per-tile collision flags (upstream shape: bit 0 = blocked, bit 1 = west
/// wall, ... kept minimal for now).
#[derive(Debug, Default, Clone, Copy)]
pub struct TileFlags {
    pub blocked: bool,
    pub wall_west: bool,
    pub wall_east: bool,
    pub wall_north: bool,
    pub wall_south: bool,
}

impl TileFlags {
    /// Blocks stepping from `from` onto this tile coming from direction.
    pub fn blocks_entry(&self) -> bool {
        self.blocked
    }
}

/// Tile-collision source. The map system provides a real implementation.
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

/// Collision from real 530 terrain (`mX_Y` chunks decoded from the cache).
///
/// Terrain flags cover water, cliffs and bridges; wall objects (the XTEA
/// encrypted `l` files) are tracked by issue #34. Chunks load lazily per
/// 64x64 map square; absent chunks behave as open terrain.
pub struct TerrainMap {
    cache: rs2009_protocol::cache::DiskCache,
    chunks: std::collections::HashMap<(i32, i32), Option<rs2009_protocol::cache::TerrainChunk>>,
}

impl TerrainMap {
    pub fn open(dir: &std::path::Path) -> Option<Self> {
        let cache = rs2009_protocol::cache::DiskCache::open_optional(dir)?;
        tracing::info!(dir = %dir.display(), "terrain collisions enabled from cache");
        Some(Self {
            cache,
            chunks: std::collections::HashMap::new(),
        })
    }

    /// Loads a 64x64 chunk on demand (missing chunks become open terrain).
    pub fn ensure_chunk(&mut self, chunk_x: i32, chunk_y: i32) {
        if self.chunks.contains_key(&(chunk_x, chunk_y)) {
            return;
        }
        let chunk = match self.cache.terrain_chunk(chunk_x, chunk_y) {
            Ok(chunk) => chunk,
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
            return TileFlags::default();
        };
        let lx = (x % 64) as usize;
        let ly = (y % 64) as usize;
        let effective = chunk.collision_plane(lx, ly, plane);
        let tile = &chunk.tiles[effective as usize][lx][ly];
        if tile.blocked() {
            TileFlags {
                blocked: true,
                ..Default::default()
            }
        } else {
            TileFlags::default()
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
        for npc in npcs {
            self.ensure_chunk((npc.position.x / 64) as i32, (npc.position.y / 64) as i32);
        }
    }
}

impl TileMap for TerrainMap {
    fn flags(&self, x: u16, y: u16, plane: u8) -> TileFlags {
        self.chunk_flags(x, y, plane)
    }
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
    let flags = map.flags(step.x, step.y, step.plane);
    if flags.blocks_entry() || step.plane != current.plane {
        return current;
    }
    step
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
                    ..Default::default()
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
    fn open_world_passes_everything() {
        let map = OpenWorldMap;
        let current = Position {
            x: 0,
            y: 0,
            plane: 0,
        };
        let anywhere = Position {
            x: 9999,
            y: 9999,
            plane: 0,
        };
        assert_eq!(apply_step(&map, current, anywhere), anywhere);
    }
}
