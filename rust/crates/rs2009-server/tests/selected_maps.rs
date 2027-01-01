//! Opt-in smoke check for maps-only reference output. Object definitions are
//! absent, so this validates decoding and the existing movement rules with
//! fallback footprints, not complete quest scenery or client acceptance.
use rs2009_db::saves::Position;
use rs2009_protocol::cache::DiskCache;
use rs2009_server::movement::{find_path, step_allowed, wall, TerrainMap, TileMap};
use std::path::PathBuf;

#[test]
#[ignore = "requires an explicit RS2009_SELECTED_MAPS maps-only reference directory"]
fn selected_maps_decode_and_movement_obeys_loaded_boundaries() {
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
        let (base_x, base_y) = ((rx * 64) as u16, (ry * 64) as u16);
        let mut walls = 0;
        let mut blocked_crossings = 0;
        let mut wall_crossings = 0;
        let mut route = None;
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
             object definition footprints unavailable",
            locs.len(),
            path.len()
        );
    }
}
