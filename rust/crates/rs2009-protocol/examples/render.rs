use rs2009_protocol::cache::DiskCache;
fn main() {
    let cache = DiskCache::open("/home/z/my-project/realcache").unwrap();
    for id in [1342u16, 799, 1155, 1156, 1157, 1158, 1373, 1374, 5906] {
        match cache.loc_def(id) {
            Ok(Some(d)) => println!(
                "loc {id}: '{}' models={:?} types={:?}",
                d.name, d.models, d.types
            ),
            _ => println!("loc {id}: none"),
        }
    }
}
