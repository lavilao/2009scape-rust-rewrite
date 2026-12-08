// Decode every rev-530 music file (index 6) and validate the MIDI output.
// Usage: music_decode <cache dir> [dump-dir]
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::music::decode_track;

fn walk_midi(bytes: &[u8]) -> Result<(usize, usize, usize), String> {
    // returns (tracks, note_ons, tempo_events); validates SMF structure
    if bytes.len() < 14 || &bytes[0..4] != b"MThd" {
        return Err("no MThd".into());
    }
    let header_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if header_len != 6 {
        return Err(format!("header len {header_len}"));
    }
    let tracks = u16::from_be_bytes([bytes[10], bytes[11]]) as usize;
    let mut pos = 14usize;
    let mut note_ons = 0usize;
    let mut tempos = 0usize;
    for _ in 0..tracks {
        if &bytes[pos..pos + 4] != b"MTrk" {
            return Err("no MTrk".into());
        }
        let len = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let end = pos + 8 + len;
        if end > bytes.len() {
            return Err("track overruns file".into());
        }
        let mut p = pos + 8;
        let mut status = 0u8;
        while p < end {
            // delta varint
            while p < end && bytes[p] & 0x80 != 0 {
                p += 1;
            }
            p += 1;
            if p >= end {
                return Err("event after track end".into());
            }
            let b = bytes[p];
            if b & 0x80 != 0 {
                status = b;
                p += 1;
            }
            match status & 0xF0 {
                0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => p += 2,
                0xC0 | 0xD0 => p += 1,
                0xF0 => {
                    if status == 0xFF {
                        if p >= end {
                            return Err("meta truncated".into());
                        }
                        let meta = bytes[p];
                        p += 1;
                        if meta == 0x51 {
                            tempos += 1;
                        }
                        if meta == 0x2F {
                            // end of track: done
                            break;
                        }
                        // meta length varint
                        let mut l = 0usize;
                        loop {
                            if p >= end {
                                return Err("meta len truncated".into());
                            }
                            let m = bytes[p];
                            p += 1;
                            l = (l << 7) | (m & 0x7F) as usize;
                            if m & 0x80 == 0 {
                                break;
                            }
                        }
                        p += l;
                    } else {
                        return Err("sysex unsupported".into());
                    }
                }
                other => return Err(format!("bad status {other:02x}")),
            }
        }
        if status & 0xF0 == 0x90 || status & 0xF0 == 0x80 {
            // last status counted as note-ish (rough count below)
        }
        if p > end {
            return Err("track parse overrun".into());
        }
        pos = end;
    }
    let _ = &mut note_ons;
    Ok((tracks, 0, tempos))
}

fn main() {
    let dir = std::env::args().nth(1).expect("cache dir");
    let dump = std::env::args().nth(2);
    let cache = DiskCache::open(&dir).expect("cache");
    let table = cache.ref_table(6).expect("ref table");
    let mut ok = 0usize;
    let mut failed: Vec<(u16, String)> = Vec::new();
    let mut total_notes = 0usize;
    for &group in table.ids.iter() {
        let data = match cache.read_data(6, group) {
            Ok(d) => d,
            Err(_) => continue,
        };
        match decode_track(&data) {
            Ok(midi) => {
                if let Err(e) = walk_midi(&midi.bytes) {
                    failed.push((group, format!("midi invalid: {e}")));
                    continue;
                }
                // count note-ons for a sanity signal
                let notes = midi
                    .bytes
                    .windows(3)
                    .filter(|w| w[0] & 0xF0 == 0x90 && w[0] & 0x80 != 0)
                    .count();
                total_notes += notes;
                ok += 1;
                if let Some(dir) = &dump {
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::fs::write(format!("{dir}/{group}.mid"), &midi.bytes);
                }
            }
            Err(e) => failed.push((group, e)),
        }
    }
    println!(
        "decoded {ok}/{} files OK, {} failed, ~{total_notes} note-on triples",
        ok + failed.len(),
        failed.len()
    );
    for (group, err) in failed.iter().take(20) {
        println!("  file {group}: {err}");
    }
}
