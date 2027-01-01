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
