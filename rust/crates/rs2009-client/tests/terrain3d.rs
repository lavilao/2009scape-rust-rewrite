//! Real-cache verification for the 3D terrain mesh (#39). Ignored by
//! default (CI has no cache); run explicitly:
//!
//! ```text
//! RS2009_CACHE=/path/to/cache cargo test -p rs2009-client --test terrain3d -- --ignored --nocapture
//! ```

use rs2009_client::mesh::build_terrain;
use rs2009_client::world::WorldMap;

#[test]
#[ignore = "needs a real 530 cache directory (RS2009_CACHE)"]
fn real_cache_terrain_mesh_builds() {
    let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE points at the 530 cache dir");
    let mut map = WorldMap::open(Some(dir.as_ref()));
    assert!(map.has_cache(), "cache must open from {dir}");

    let m = build_terrain(&mut map, 0, 3222, 3218, 24);
    let tiles = (2 * 24 + 1) * (2 * 24 + 1);
    assert_eq!(m.idx.len(), tiles * 6, "two triangles per tile");
    assert_eq!(m.verts.len(), tiles * 4, "four shared corners per tile");

    // heights from the real map: Lumbridge is not flat
    let ys: Vec<f32> = m.verts.iter().map(|v| v.pos[1]).collect();
    let (min_y, max_y) = ys
        .iter()
        .cloned()
        .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    println!("height range: {min_y} .. {max_y}");
    assert!(max_y > min_y, "real terrain must have elevation");

    // colors from the real palette
    let colors: std::collections::HashSet<u32> = m
        .verts
        .iter()
        .map(|v| {
            (v.color[0] * 255.0) as u32 * 65536
                + (v.color[1] * 255.0) as u32 * 256
                + (v.color[2] * 255.0) as u32
        })
        .collect();
    println!("distinct colors: {}", colors.len());
    assert!(colors.len() > 3, "real terrain palette is varied");
}
