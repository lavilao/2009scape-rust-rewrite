//! Dev probe: verify Runecrafting object ids in the real 530 cache.
//! Usage: cargo run -p rs2009-protocol --example probe_rc
use rs2009_protocol::cache::DiskCache;

const KEY_IDS: &[u16] = &[
    // altars
    2478, 2479, 2480, 2481, 2482, 2483, 2484, 2485, 2486, 2487, 2488, // portals
    2465, 2466, 2467, 2468, 2469, 2470, 2471, 2472, 2473, 2474, 2475, 2476, 2477, 2492,
    // essence rocks
    2491, // mysterious ruins (upstream varbit + ruina ids)
    7103, 7104, 7105, 7106, 7107, 7108, 7109, 7110, 7111, 7112, 7113, 7114, 7115, 7116, 7117, 7118,
    7119, 7120, 7121, 7122, 7123, 7124,
];

fn main() {
    let cache = DiskCache::open("/home/z/my-project/realcache").expect("open cache");
    // (label, region x, region y) — full-region scan
    let probes: &[(&str, i32, i32)] = &[
        ("air surface", 46, 51),
        ("mind surface", 46, 54),
        ("water surface", 49, 49),
        ("earth surface", 51, 54),
        ("fire surface", 51, 50),
        ("body surface", 47, 53),
        ("air interior", 44, 75),
        ("mind interior", 43, 75),
        ("water interior", 54, 75),
        ("earth interior", 41, 75),
        ("fire interior", 40, 75),
        ("body interior", 39, 75),
        ("essence mine", 45, 75),
    ];
    for (label, rx, ry) in probes {
        match cache.locs_chunk(*rx, *ry) {
            Ok(Some(locs)) => {
                let hits: Vec<_> = locs
                    .iter()
                    .filter(|l| KEY_IDS.contains(&l.obj_id))
                    .collect();
                println!("== {label} (region {rx},{ry}): {} key locs", hits.len());
                for l in hits.iter().take(40) {
                    println!(
                        "  obj {} at ({},{}) plane {} type {} rot {}",
                        l.obj_id,
                        l.x as i32 + rx * 64,
                        l.y as i32 + ry * 64,
                        l.plane,
                        l.loc_type,
                        l.rotation
                    );
                }
            }
            Ok(None) => println!("== {label}: region {rx},{ry} NOT IN CACHE"),
            Err(e) => println!("== {label}: ERR {e}"),
        }
    }
}
