//! Dev probe: dump cache index inventory + name hashes for archive discovery.
//! Usage: cargo run -p rs2009-protocol --example probe [cache-dir] [index]
use rs2009_protocol::cache::{jag_name_hash, DiskCache};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/home/z/my-project/realcache".into());
    let idx: u8 = std::env::args()
        .nth(2)
        .map(|s| s.parse().unwrap())
        .unwrap_or(255);
    let cache = DiskCache::open(&dir).expect("open cache");
    for index in 0..=28u8 {
        match cache.ref_table(index) {
            Ok(t) => println!(
                "idx{index:2}: entries={} named={}",
                t.entry_count,
                t.names.len()
            ),
            Err(e) => println!("idx{index:2}: REF FAIL {e}"),
        }
    }
    if idx != 255 {
        if let Ok(table) = cache.ref_table(idx) {
            // try to name archives with common RS archive names
            let candidates = [
                "config",
                "npc_defs",
                "item_defs",
                "loc_defs",
                "object_defs",
                "npc_defs",
                "seq_defs",
                "spot_anim",
                "ident_kit",
                "struct_defs",
                "enum_defs",
                "varp_defs",
                "var_client_defs",
                "varbit_defs",
                "hitbar_defs",
                "anim_defs",
                "frame_defs",
                "frame_base",
                "models",
                "model",
                "medias",
                "interface_defs",
                "sprites",
                "titles",
                "blobs",
                "defaults",
                "textures",
                "binary",
                "worldmap",
                "map_defs",
            ];
            let mut hits = Vec::new();
            for name in candidates {
                if let Some(id) = table.find_name(name) {
                    hits.push(format!("{name} -> file {id}"));
                }
            }
            println!("idx{idx} name matches: {}", hits.join(", "));
            let _ = jag_name_hash("unused");
            let mut by_id: Vec<_> = table.names.iter().collect();
            by_id.sort_by_key(|(_, id)| **id);
            for (hash, id) in by_id.iter().take(60) {
                println!("  file {id:4} name hash {hash}");
            }
        }
    }
}
