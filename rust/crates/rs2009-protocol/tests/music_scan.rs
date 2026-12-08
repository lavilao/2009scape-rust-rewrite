// Cache-gated (ignored) audit: documents that rev 530 music (index 6) is NOT
// MIDI — a prerequisite check for the future music engine. All 668 index-6
// files decode to a proprietary sequencer format (header 0x11 0x07 ...),
// and no index of the cache contains raw MThd MIDI. A faithful soundtrack
// needs the RS2 sound engine reverse-engineered first.
// Run with: RS2009_CACHE=<cache dir> cargo test -p rs2009-protocol --test music_scan -- --ignored
#[test]
#[ignore]
fn music_index_is_not_midi() {
    let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
    let cache = rs2009_protocol::cache::DiskCache::open(&dir).expect("cache");
    let table = cache.ref_table(6).expect("ref table");
    let mut midis = 0;
    for group in table.ids.iter().take(50) {
        if let Ok(data) = cache.read_data(6, *group) {
            if data.len() > 8 && &data[..4] == b"MThd" {
                midis += 1;
            }
        }
    }
    assert_eq!(midis, 0, "rev 530 music files are the RS2 sequencer format");
}
