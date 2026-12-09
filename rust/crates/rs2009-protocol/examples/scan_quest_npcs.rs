use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::interfaces::decode_interface;

fn main() {
    let dir = std::env::args().nth(1).expect("cache dir");
    let cache = DiskCache::open(&dir).expect("cache");
    println!("=== group 548 (game frame): sprite + text children ===");
    let Ok(files) = cache.group_files(3, 548) else {
        return;
    };
    for (file, data) in &files {
        let id = (548i32 << 16) | *file as i32;
        let Ok(def) = decode_interface(id, data) else {
            continue;
        };
        if def.kind == 5 && def.sprite_id > 0 {
            println!(
                "  c{file}: sprite={} at {},{} {}x{}",
                def.sprite_id,
                def.original_x,
                def.original_y,
                def.original_width,
                def.original_height
            );
        } else if def.kind == 4 && def.text.is_some() {
            let t = def.text.clone().unwrap().replace('\n', "\\n");
            println!(
                "  c{file}: text=\"{}\" at {},{}",
                &t[..t.len().min(40)],
                def.original_x,
                def.original_y
            );
        }
    }
    // and the dialogue group 64 full dump
    println!("=== group 64 (dialogue) ===");
    let Ok(files) = cache.group_files(3, 64) else {
        return;
    };
    for (file, data) in &files {
        let id = (64i32 << 16) | *file as i32;
        let Ok(def) = decode_interface(id, data) else {
            continue;
        };
        let t = def.text.clone().unwrap_or_default().replace('\n', "\\n");
        println!(
            "  c{file}: kind={} at {},{} {}x{} sprite={} text=\"{}\"",
            def.kind,
            def.original_x,
            def.original_y,
            def.original_width,
            def.original_height,
            def.sprite_id,
            &t[..t.len().min(40)]
        );
    }
}
