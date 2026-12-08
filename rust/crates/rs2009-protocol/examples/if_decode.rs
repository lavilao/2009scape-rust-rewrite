// Parse every IF1 interface definition in cache index 3 and report stats.
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::interfaces::decode_interface;
fn main() {
    let cache = DiskCache::open(std::env::args().nth(1).expect("cache")).unwrap();
    let table = cache.ref_table(3).expect("ref table");
    let mut groups = 0;
    let mut components = 0;
    let mut failed = 0usize;
    let mut kinds = [0usize; 9];
    let mut names: Vec<(i32, usize)> = Vec::new();
    for &group in table.ids.iter() {
        let Ok(files) = cache.group_files(3, group) else {
            continue;
        };
        groups += 1;
        let mut count = 0;
        for (file, data) in files {
            let id = ((group as i32) << 16) | file as i32;
            match decode_interface(id, &data) {
                Ok(d) => {
                    components += 1;
                    count += 1;
                    if (d.kind as usize) < 9 {
                        kinds[d.kind as usize] += 1;
                    }
                }
                Err(_) => failed += 1,
            }
        }
        names.push((group as i32, count));
    }
    println!(
        "groups {groups}, components {components}, failed {failed}\n\
         kinds (layer/graphic/grid/rect/text/sprite/model/grid7/tip): {kinds:?}"
    );
    // the famous screens
    for probe in [149, 275, 12, 14, 548, 751] {
        if let Some((g, c)) = names.iter().find(|(g, _)| *g == probe) {
            println!("  interface {g}: {c} components");
        }
    }
}
