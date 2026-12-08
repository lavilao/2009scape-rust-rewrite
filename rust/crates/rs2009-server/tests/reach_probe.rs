// Cache-gated (ignored) probe: with every castle door opened, the kitchen
// approach tile (3209,3216) — one tile north of the Cook — must be reachable
// by A* from the courtyard. The Cook's own tile is furniture-blocked in the
// real map, which is fine: the talk reach is 3 tiles.
// Run with: RS2009_CACHE_DIR=<cache dir> cargo test -p rs2009-server --test reach_probe -- --ignored
use rs2009_db::saves::Position;

#[test]
#[ignore]
fn kitchen_approach_reachable_with_doors_open() {
    let dir = std::env::var("RS2009_CACHE_DIR").expect("RS2009_CACHE_DIR");
    let mut map =
        rs2009_server::movement::TerrainMap::open(std::path::Path::new(&dir)).expect("terrain map");
    let npcs = vec![];
    let spawn = Position {
        x: 3222,
        y: 3218,
        plane: 0,
    };
    map.preload_around(&npcs, spawn);
    // open every Door/Gate loc on plane 0 of the spawn chunks
    for x in 3200..3264u16 {
        for y in 3200..3264u16 {
            for id in [12348u16, 12349, 12350, 36844, 36845, 36846, 36847, 36848] {
                if let Some(loc) = map.loc_at(x, y, 0, id) {
                    map.set_loc_wall(x, y, 0, loc.loc_type, loc.rotation, false);
                }
            }
        }
    }
    let from = Position {
        x: 3220,
        y: 3218,
        plane: 0,
    };
    let target = Position {
        x: 3209,
        y: 3216,
        plane: 0,
    };
    let path = rs2009_server::movement::find_path(&map, from, target, 400);
    assert!(
        path.is_some(),
        "the kitchen approach tile must be reachable with the doors open"
    );
}
