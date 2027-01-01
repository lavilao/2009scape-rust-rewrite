//! Optional original-map collision approaches. Uses configured keys, no downloads.
use rs2009_db::saves::Position;
use rs2009_protocol::cache::DiskCache;
use rs2009_server::movement::{approach, step_allowed, TerrainMap, TileMap};

#[test]
#[ignore = "requires RS2009_DIGSITE_MAPS selected maps and scenery definitions"]
fn original_digsite_selected_base_collision_and_six_local_approaches() {
    let path = std::path::PathBuf::from(
        std::env::var_os("RS2009_DIGSITE_MAPS").expect("selected cache path"),
    );
    let cache = DiskCache::open(&path).unwrap();
    let mut map = TerrainMap::open(&path).unwrap();
    let mut count = 0;
    for ry in [52, 53, 152, 153] {
        map.ensure_chunk(52, ry);
        let locations = cache.locs_chunk(52, ry).unwrap().unwrap();
        count += locations.len();
        for loc in locations {
            assert!(
                map.has_decoded_loc_definition(loc.obj_id),
                "fallback for {}",
                loc.obj_id
            );
        }
    }
    assert_eq!(count, 13281);
    for (x, y) in [
        (3357, 3372),
        (3374, 3378),
        (3364, 3378),
        (3354, 3332),
        (3366, 3334),
        (3373, 9746),
    ] {
        let goal = Position { x, y, plane: 0 };
        let mut found = None;
        'candidates: for dx in -4i16..=4 {
            for dy in -4i16..=4 {
                if dx.abs().max(dy.abs()) <= 1 {
                    continue;
                }
                let (Some(x), Some(y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                let from = Position { x, y, plane: 0 };
                if map.flags(x, y, 0).blocked {
                    continue;
                }
                if let Some(route) = approach(&map, from, goal).filter(|r| !r.is_empty()) {
                    found = Some((from, route));
                    break 'candidates;
                }
            }
        }
        let (from, route) = found.unwrap_or_else(|| panic!("no local approach to {x},{y}"));
        let mut previous = from;
        for tile in &route {
            assert!(step_allowed(&map, previous, *tile));
            assert_eq!(tile.x / 64, 52);
            assert!([52, 53, 152, 153].contains(&(tile.y / 64)));
            previous = *tile;
        }
        assert_ne!(previous, goal);
        assert!(previous.x.abs_diff(x).max(previous.y.abs_diff(y)) <= 1);
        eprintln!(
            "approach to {x},{y} from {},{} took {} steps",
            from.x,
            from.y,
            route.len()
        );
    }
}
