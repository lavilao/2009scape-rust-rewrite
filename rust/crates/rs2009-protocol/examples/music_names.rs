// Look up known track names in idx6 (ref-table name hashes).
use rs2009_protocol::cache::DiskCache;
fn main() {
    let cache = DiskCache::open(std::env::args().nth(1).expect("cache")).unwrap();
    for name in [
        "Sea Shanty 2",
        "Harmony",
        "Adventure",
        "Start",
        "Wander",
        "Yesteryear",
        "Goblin Village",
        "Lumbridge",
        "Scape Soft",
        "Scape Main",
        "Fanfare",
        "Book of Spells",
        "Sunrise",
        "Nightfall",
        "Expanse",
        "Voices",
        "The Trade Parade",
        "Spirit",
        "Sovereign",
        "Land of Snow",
    ] {
        match cache.find_archive(6, name) {
            Ok(Some(id)) => println!("{name:20} -> file {id}"),
            Ok(None) => println!("{name:20} -> (none)"),
            Err(_) => println!("{name:20} -> err"),
        }
    }
}
