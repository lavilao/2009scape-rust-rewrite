//! Local selected-map verification. Uses existing configured keys only.
use rs2009_protocol::{adventures::rag_and_bone_man as quest, cache::DiskCache};

#[test]
fn native_boiler_uses_original_anchor_and_state_zero_model() {
    let (boiler, plane) = quest::OBJECTS[0];
    assert_eq!(
        (boiler.id, boiler.x, boiler.y, plane),
        (14006, 3360, 3505, 0)
    );
}

#[test]
#[ignore = "requires RS2009_RAG_MAPS selected map and scenery definitions"]
fn original_boiler_base_and_transform_definition_match_native_anchor() {
    let path =
        std::path::PathBuf::from(std::env::var_os("RS2009_RAG_MAPS").expect("selected cache path"));
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(path.join("selected-map-collision-manifest.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        manifest["revision"],
        "88f3482b0f86f9d8e22bab6172950c664d512d33"
    );
    assert_eq!(manifest["cache_revision"], 530);
    assert_eq!(manifest["allowed_indexes"], serde_json::json!([5, 16, 255]));
    assert_eq!(manifest["regions"], serde_json::json!([[52, 54]]));
    let cache = DiskCache::open(path).unwrap();
    let locations = cache.locs_chunk(52, 54).unwrap().unwrap();
    let bases = locations
        .iter()
        .filter(|loc| loc.obj_id == 14004)
        .collect::<Vec<_>>();
    assert_eq!(bases.len(), 1);
    let base = bases[0];
    assert_eq!(
        (base.x, base.y, base.plane, base.loc_type, base.rotation),
        (32, 49, 0, 10, 0)
    );
    let (boiler, plane) = quest::OBJECTS[0];
    assert_eq!(
        (boiler.x, boiler.y, plane),
        (
            52 * 64 + u16::from(base.x),
            54 * 64 + u16::from(base.y),
            base.plane
        )
    );
    let def = cache.loc_def(base.obj_id).unwrap().unwrap();
    let transforms = def.transforms.unwrap();
    assert_eq!(transforms.varbit, Some(2046));
    assert_eq!(transforms.varp, None);
    assert_eq!(transforms.fallback, None);
    assert_eq!(
        transforms.children,
        vec![
            Some(14006),
            Some(14005),
            Some(14007),
            Some(14008),
            Some(14009)
        ]
    );
    assert_eq!(transforms.child_for_state(0), Some(boiler.id));
    for child in transforms.children.iter().flatten() {
        let state = cache.loc_def(*child).unwrap().unwrap();
        assert_eq!(state.name, "Pot-boiler");
        assert_eq!((state.size_x, state.size_y), (1, 1));
    }
    assert_eq!(
        cache.loc_def(14007).unwrap().unwrap().actions[0].as_deref(),
        Some("Remove-pot")
    );
    assert_eq!(
        cache.loc_def(14009).unwrap().unwrap().actions[0].as_deref(),
        Some("Remove-bone")
    );
}
