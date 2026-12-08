use rs2009_server::movement::TileMap;
// Probe: which tiles near the kitchen are walkable (ignored test).
#[test]
#[ignore]
fn kitchen_tiles() {
    let dir = std::env::var("RS2009_CACHE_DIR").expect("RS2009_CACHE_DIR");
    let mut map =
        rs2009_server::movement::TerrainMap::open(std::path::Path::new(&dir)).expect("terrain map");
    let npcs = vec![];
    let spawn = rs2009_db::saves::Position {
        x: 3222,
        y: 3218,
        plane: 0,
    };
    map.preload_around(&npcs, spawn);
    // clear every Door loc on plane 0 (all doors open)
    for x in 3200..3264u16 {
        for y in 3200..3264u16 {
            for id in [12348u16, 12349, 12350, 36844, 36845, 36846, 36847, 36848] {
                if let Some(loc) = map.loc_at(x, y, 0, id) {
                    map.set_loc_wall(x, y, 0, loc.loc_type, loc.rotation, false);
                }
            }
        }
    }
    // walkability map of the kitchen area
    for y in (3212..3224).rev() {
        let mut row = String::new();
        for x in 3204..3216 {
            let flags = map.flags(x, y, 0);
            row.push(if flags.blocks_entry() { '#' } else { '.' });
        }
        println!("y={y}: {row}   (x 3204..3215)");
    }
    // try paths to several interior tiles from the courtyard
    let from = rs2009_db::saves::Position {
        x: 3220,
        y: 3218,
        plane: 0,
    };
    for target in [
        (3209u16, 3217u16),
        (3208, 3217),
        (3210, 3217),
        (3209, 3216),
        (3209, 3218),
        (3210, 3219),
        (3211, 3217),
        (3206, 3217),
        (3205, 3217),
    ] {
        let to = rs2009_db::saves::Position {
            x: target.0,
            y: target.1,
            plane: 0,
        };
        let path = rs2009_server::movement::find_path(&map, from, to, 400);
        println!(
            "path to ({},{}) -> {:?}",
            target.0,
            target.1,
            path.as_ref().map(|p| p.len())
        );
    }
}
