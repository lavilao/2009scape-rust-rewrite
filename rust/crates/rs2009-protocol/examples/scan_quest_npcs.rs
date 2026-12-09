// Scans the real 530 cache loc definitions for the blurite rock id.
use rs2009_protocol::cache::DiskCache;

fn main() {
    let dir = std::env::args().nth(1).expect("cache dir");
    let cache = DiskCache::open(&dir).expect("cache");
    for id in 2080..2130u16 {
        if let Ok(Some(def)) = cache.loc_def(id) {
            if def.name.to_lowercase().contains("rock") || def.name.to_lowercase().contains("blurite") {
                println!("{id}\t{}", def.name);
            }
        }
    }
}
