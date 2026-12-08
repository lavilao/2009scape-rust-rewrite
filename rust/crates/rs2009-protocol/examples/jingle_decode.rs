// Test whether idx 11 (jingles) uses the same packed-MIDI format.
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::music::decode_track;
fn main() {
    let cache = DiskCache::open(std::env::args().nth(1).expect("cache")).unwrap();
    for index in [6u8, 11u8, 3u8] {
        let Ok(table) = cache.ref_table(index) else {
            println!("index {index}: (no ref table)");
            continue;
        };
        let mut ok = 0;
        let mut fail = 0;
        let mut first_err = String::new();
        for &g in table.ids.iter() {
            if let Ok(d) = cache.read_data(index, g) {
                match decode_track(&d) {
                    Ok(_) => ok += 1,
                    Err(e) => {
                        fail += 1;
                        if first_err.is_empty() {
                            first_err = format!("file {g}: {e}");
                        }
                    }
                }
            }
        }
        println!(
            "index {index}: {} files, {ok} decode, {fail} fail{}",
            table.ids.len(),
            if first_err.is_empty() {
                String::new()
            } else {
                format!(" (first: {first_err})")
            }
        );
    }
}
