//! Opt-in selected map checks and scenery-ID export through the existing loader.
//! The collision variant requires every selected base footprint to decode.
use rs2009_db::saves::Position;
use rs2009_protocol::cache::DiskCache;
use rs2009_server::movement::{find_path, step_allowed, wall, TerrainMap, TileMap};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub(super) fn validate_selected_maps(require_definitions: bool) {
    let dir =
        PathBuf::from(std::env::var_os("RS2009_SELECTED_MAPS").expect("RS2009_SELECTED_MAPS"));
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("selected-maps-manifest.json"))
            .expect("completed map fetch manifest"),
    )
    .unwrap();
    assert_eq!(manifest["cache_revision"], 530);
    assert_eq!(manifest["allowed_indexes"], serde_json::json!([5, 255]));
    let regions = manifest["regions"].as_array().expect("explicit regions");
    assert!(!regions.is_empty());
    let cache = DiskCache::open(&dir).expect("selected sparse cache");
    let mut map = TerrainMap::open(&dir).expect("movement cache");
    let collision = require_definitions.then(|| {
        let data = std::fs::read(dir.join("selected-map-collision-manifest.json")).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(value["allowed_indexes"], serde_json::json!([5, 16, 255]));
        assert_eq!(value["revision"], manifest["revision"]);
        assert_eq!(value["regions"], manifest["regions"]);
        value
    });
    let mut all_ids = BTreeSet::new();
    let pos = |x, y, plane| Position { x, y, plane };
    for region in regions {
        let rx = region[0].as_i64().unwrap() as i32;
        let ry = region[1].as_i64().unwrap() as i32;
        let terrain = cache
            .terrain_chunk(rx, ry)
            .expect("terrain must decode using the established loader")
            .expect("selected terrain must exist");
        let locs = cache
            .locs_chunk(rx, ry)
            .expect("locs must decode with existing configured keys")
            .expect("selected locs must exist");
        assert!(!locs.is_empty(), "empty selected scenery {rx},{ry}");
        map.ensure_chunk(rx, ry);
        all_ids.extend(locs.iter().map(|loc| loc.obj_id));
        let mut definitions = HashMap::new();
        if require_definitions {
            use rs2009_protocol::model::{decode_loc_def, LOC_DEF_INDEX};
            for group in locs
                .iter()
                .map(|loc| loc.obj_id >> 8)
                .collect::<BTreeSet<_>>()
            {
                for (sub, bytes) in cache.group_files(LOC_DEF_INDEX, group).unwrap() {
                    if locs.iter().any(|loc| loc.obj_id == (group << 8 | sub)) {
                        definitions.insert(group << 8 | sub, decode_loc_def(&bytes).unwrap());
                    }
                }
            }
            for loc in &locs {
                assert!(
                    map.has_decoded_loc_definition(loc.obj_id),
                    "movement used fallback for loc {} in {rx},{ry}",
                    loc.obj_id
                );
                assert!(definitions.contains_key(&loc.obj_id));
            }
        }
        let (base_x, base_y) = ((rx * 64) as u16, (ry * 64) as u16);
        let mut walls = 0;
        let mut blocked_crossings = 0;
        let mut wall_crossings = 0;
        let mut route = None;
        let mut footprint_tiles = 0;
        if require_definitions {
            for loc in &locs {
                let def = &definitions[&loc.obj_id];
                if !def.solid || !(9..=21).contains(&loc.loc_type) {
                    continue;
                }
                let (w, h) = if loc.rotation & 1 == 0 {
                    (def.size_x.max(1), def.size_y.max(1))
                } else {
                    (def.size_y.max(1), def.size_x.max(1))
                };
                if w == 1 && h == 1 {
                    continue;
                }
                let x = usize::from(loc.x);
                let y = usize::from(loc.y);
                let plane = if terrain.tiles[1][x][y].bridge() {
                    let Some(p) = loc.plane.checked_sub(1) else {
                        continue;
                    };
                    p
                } else {
                    loc.plane
                };
                for dx in 0..u16::from(w) {
                    for dy in 0..u16::from(h) {
                        if (dx == 0 && dy == 0)
                            || x + usize::from(dx) >= 64
                            || y + usize::from(dy) >= 64
                        {
                            continue;
                        }
                        let tx = loc.x + dx as u8;
                        let ty = loc.y + dy as u8;
                        if terrain.is_walkable(tx as usize, ty as usize, plane) {
                            assert!(
                                map.flags(base_x + u16::from(tx), base_y + u16::from(ty), plane)
                                    .blocked
                            );
                            footprint_tiles += 1;
                        }
                    }
                }
            }
            assert!(
                footprint_tiles > 0,
                "no real multi-tile footprints checked in {rx},{ry}"
            );
        }
        for x in 1..63u16 {
            for y in 1..63u16 {
                let from = pos(base_x + x, base_y + y, 0);
                let to = pos(base_x + x + 1, base_y + y, 0);
                let here = map.flags(from.x, from.y, 0);
                let there = map.flags(to.x, to.y, 0);
                walls += usize::from(here.walls != 0);
                if !here.blocked
                    && !there.blocked
                    && here.walls & wall::EAST != 0
                    && there.walls & wall::WEST != 0
                {
                    assert!(
                        !step_allowed(&map, from, to),
                        "east wall must block crossing"
                    );
                    assert!(
                        !step_allowed(&map, to, from),
                        "west wall must block crossing"
                    );
                    wall_crossings += 1;
                }
                if step_allowed(&map, from, to) {
                    if route.is_none() && !here.blocked {
                        // A nontrivial local path entirely within this square.
                        let goal = pos(base_x + (x + 4).min(62), base_y + y, 0);
                        if let Some(path) = find_path(&map, from, goal, 4096) {
                            if path.len() >= 4 {
                                route = Some((from, goal, path));
                            }
                        }
                    }
                } else {
                    blocked_crossings += 1;
                }
            }
        }
        assert!(
            wall_crossings > 0,
            "no isolated wall crossings checked for {rx},{ry}"
        );
        assert!(walls > 0, "no loc wall bits loaded for {rx},{ry}");
        assert!(blocked_crossings > 0, "no blocked crossings for {rx},{ry}");
        let (mut from, goal, path) = route.expect("at least one local walkable route");
        for to in &path {
            assert!(step_allowed(&map, from, *to));
            from = *to;
        }
        assert_eq!(from, goal);
        // The west neighbour is unselected in the documented reference set.
        // Sparse idx5 entries prevent reads of unselected archives.
        let neighbour = serde_json::json!([rx - 1, ry]);
        if rx > 0 && !regions.contains(&neighbour) {
            map.ensure_chunk(rx - 1, ry);
            assert!(map.flags(base_x - 1, base_y + 32, 0).blocked);
            assert!(!step_allowed(
                &map,
                pos(base_x, base_y + 32, 0),
                pos(base_x - 1, base_y + 32, 0)
            ));
        }
        let terrain_blocked = (0..64)
            .flat_map(|x| (0..64).map(move |y| (x, y)))
            .filter(|&(x, y)| !terrain.is_walkable(x, y, 0))
            .count();
        eprintln!(
            "selected {rx},{ry}: {} locs, {terrain_blocked} terrain-blocked ground tiles, \
             {walls} wall tiles, {blocked_crossings} blocked east crossings, {} legal path steps; \
             {footprint_tiles} real footprint extension tiles; definitions required={require_definitions}",
            locs.len(),
            path.len()
        );
    }
    if let Some(collision) = collision {
        assert_eq!(
            serde_json::json!(all_ids),
            collision["loc_ids"],
            "definition selection must equal actual decoded scenery IDs"
        );
    }
}
