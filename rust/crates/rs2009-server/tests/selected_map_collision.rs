//! Opt-in export and strict base-scenery collision checks; no key discovery.
use rs2009_protocol::cache::DiskCache;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[path = "support/selected_maps.rs"]
mod validation;

#[test]
#[ignore = "requires RS2009_SELECTED_MAPS and a new RS2009_SELECTED_LOCS export path"]
fn selected_maps_export_loc_ids() {
    let dir = PathBuf::from(std::env::var_os("RS2009_SELECTED_MAPS").expect("cache path"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("selected-maps-manifest.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["allowed_indexes"], serde_json::json!([5, 255]));
    assert_eq!(manifest["cache_revision"], 530);
    let cache = DiskCache::open(&dir).unwrap();
    let mut ids = BTreeSet::new();
    for region in manifest["regions"].as_array().unwrap() {
        let locs = cache
            .locs_chunk(
                region[0].as_i64().unwrap() as i32,
                region[1].as_i64().unwrap() as i32,
            )
            .unwrap()
            .unwrap();
        assert!(!locs.is_empty());
        ids.extend(locs.iter().map(|loc| loc.obj_id));
    }
    let path = PathBuf::from(std::env::var_os("RS2009_SELECTED_LOCS").expect("export path"));
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    serde_json::to_writer_pretty(
        &mut output,
        &serde_json::json!({
            "source_manifest": manifest, "loc_ids": ids,
        }),
    )
    .unwrap();
    eprintln!("exported {} distinct decoded scenery IDs", ids.len());
}

#[test]
#[ignore = "requires RS2009_SELECTED_MAPS combined maps/collision cache"]
fn selected_maps_real_definitions_have_no_movement_fallbacks() {
    validation::validate_selected_maps(true);
}

#[test]
#[ignore = "requires RS2009_RAG_MAPS selected map and scenery definitions"]
fn rag_boiler_original_approach_uses_real_scenery_collision() {
    use rs2009_db::saves::Position;
    use rs2009_server::movement::{approach, step_allowed, TerrainMap, TileMap};
    let path = PathBuf::from(std::env::var_os("RS2009_RAG_MAPS").expect("selected cache path"));
    let cache = DiskCache::open(&path).unwrap();
    let mut map = TerrainMap::open(&path).unwrap();
    map.ensure_chunk(52, 54);
    let locations = cache.locs_chunk(52, 54).unwrap().unwrap();
    for loc in &locations {
        assert!(
            map.has_decoded_loc_definition(loc.obj_id),
            "missing definition {}",
            loc.obj_id
        );
    }
    let boiler = Position {
        x: 3360,
        y: 3505,
        plane: 0,
    };
    // Missing neighbouring squares stay blocked and cannot supply an alternate route.
    let from = Position {
        x: 3362,
        y: 3503,
        plane: 0,
    };
    assert!(!map.flags(from.x, from.y, 0).blocked);
    let route = approach(&map, from, boiler).expect("local boiler approach");
    assert!(!route.is_empty());
    let mut previous = from;
    for tile in &route {
        assert_eq!((tile.x / 64, tile.y / 64), (52, 54));
        assert!(step_allowed(&map, previous, *tile));
        previous = *tile;
    }
    assert!(
        previous
            .x
            .abs_diff(boiler.x)
            .max(previous.y.abs_diff(boiler.y))
            <= 1
    );
    assert_ne!(previous, boiler);
}
