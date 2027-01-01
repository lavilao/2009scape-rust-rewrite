//! Selected original terrain/scenery metadata, using configured region keys only.
use rs2009_protocol::{
    adventures::{digsite as quest, Kind},
    cache::DiskCache,
};

// Native interaction ID, original map base ID, world X, world Y.
const SITES: &[(u16, u16, u16, u16)] = &[
    (2358, 2358, 3357, 3372),
    (2363, 2363, 3379, 3377),
    (17303, 17302, 3354, 3332),
    (35223, 35222, 3355, 3337),
    (2376, 2376, 3353, 3408),
    (2377, 2377, 3361, 3406),
    (2378, 2378, 3356, 3426),
    (2375, 2375, 3353, 3386),
    (2362, 2362, 3378, 9824),
    (2361, 2361, 3374, 3378),
    (17296, 2359, 3364, 3378),
    (35224, 35224, 3366, 3334),
    (17367, 17369, 3373, 9746),
];

#[test]
fn digsite_non_transport_objectives_share_verified_map_anchors() {
    assert_eq!(SITES.len(), 13);
    for &(native, _, x, y) in SITES {
        let matches = quest::OBJECTS
            .iter()
            .filter(|(s, _)| s.id == native)
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        let (site, plane) = matches[0];
        assert_eq!((site.x, site.y, *plane), (x, y, 0), "object {native}");
        for step in quest::QUEST
            .steps
            .iter()
            .filter(|s| s.kind == Kind::Inspect && s.id == native)
        {
            assert_eq!((step.x, step.y), (x, y), "journal {native}");
        }
    }
    // These selected real soil placements remain inside their source learning zones.
    for (id, (x0, y0, x1, y1)) in [
        (2376, (3350, 3404, 3357, 3412)),
        (2377, (3360, 3402, 3363, 3414)),
        (2378, (3350, 3424, 3363, 3430)),
    ] {
        let &(_, _, x, y) = SITES.iter().find(|s| s.0 == id).unwrap();
        assert!((x0..=x1).contains(&x) && (y0..=y1).contains(&y));
    }
}

#[test]
#[ignore = "requires RS2009_DIGSITE_MAPS selected maps and scenery definitions"]
fn original_digsite_bases_and_source_variants_match_thirteen_native_anchors() {
    let path = std::path::PathBuf::from(
        std::env::var_os("RS2009_DIGSITE_MAPS").expect("selected cache path"),
    );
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
    assert_eq!(
        manifest["regions"],
        serde_json::json!([[52, 52], [52, 53], [52, 152], [52, 153]])
    );
    let cache = DiskCache::open(path).unwrap();
    for &(native, base, x, y) in SITES {
        let locations = cache
            .locs_chunk(i32::from(x / 64), i32::from(y / 64))
            .unwrap()
            .unwrap();
        assert!(
            locations.iter().any(|l| l.obj_id == base
                && l.x == (x % 64) as u8
                && l.y == (y % 64) as u8
                && l.plane == 0),
            "missing {base} at {x},{y}"
        );
        let def = cache.loc_def(base).unwrap().unwrap();
        let selected = cache.loc_def(native).unwrap().unwrap();
        match (base, native) {
            (17302, 17303) | (35222, 35223) => {
                // DoorManagingPlugin opens a cupboard by replacing it with ID + 1.
                assert_eq!(native, base + 1);
                assert_eq!(def.name, "Cupboard");
                assert_eq!(def.actions[0].as_deref(), Some("Open"));
                assert_eq!(selected.name, "Cupboard");
                assert_eq!(selected.actions[1].as_deref(), Some("Search"));
                assert_eq!((def.size_x, def.size_y), (selected.size_x, selected.size_y));
            }
            (2359, 17296) | (17369, 17367) => {
                let transforms = def.transforms.unwrap();
                assert_eq!(
                    transforms.varbit,
                    Some(if base == 2359 { 2547 } else { 2548 })
                );
                assert_eq!(transforms.varp, None);
                assert_eq!(transforms.child_for_state(0), Some(native));
                assert_eq!(
                    selected.name,
                    if native == 17296 {
                        "Barrel"
                    } else {
                        "Stone Tablet"
                    }
                );
            }
            _ => assert_eq!(base, native),
        }
    }
}

// Original IDs and positions. Script destinations belong to their IDs even
// when surface and underground east/west ordering differs.
const TRANSPORTS: &[(u16, u16, u16)] = &[
    (2350, 3352, 3417),
    (2351, 3370, 3428),
    (2352, 3352, 9816),
    (2353, 3369, 9826),
    (2352, 3352, 9752),
    (2353, 3369, 9762),
];
#[test]
fn digsite_six_transports_share_original_map_anchors() {
    for &(id, x, y) in TRANSPORTS {
        assert_eq!(
            quest::OBJECTS
                .iter()
                .filter(|(s, z)| s.id == id && s.x == x && s.y == y && *z == 0)
                .count(),
            1,
            "{id} at {x},{y}"
        );
    }
    assert_eq!(quest::QUEST.steps[8].id, 2350);
    assert_eq!(
        (quest::QUEST.steps[8].x, quest::QUEST.steps[8].y),
        (3352, 3417)
    );
}
#[test]
#[ignore = "requires RS2009_DIGSITE_MAPS selected maps and scenery definitions"]
fn original_digsite_six_winch_and_rope_placements_match_native_sites() {
    let path =
        std::path::PathBuf::from(std::env::var_os("RS2009_DIGSITE_MAPS").expect("selected maps"));
    let cache = DiskCache::open(path).unwrap();
    for &(id, x, y) in TRANSPORTS {
        let locs = cache
            .locs_chunk(i32::from(x / 64), i32::from(y / 64))
            .unwrap()
            .unwrap();
        assert_eq!(
            locs.iter()
                .filter(|l| l.obj_id == id
                    && l.x == (x % 64) as u8
                    && l.y == (y % 64) as u8
                    && l.plane == 0)
                .count(),
            1,
            "{id} at {x},{y}"
        );
    }
}
