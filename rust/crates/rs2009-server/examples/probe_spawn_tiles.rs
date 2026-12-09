use rs2009_server::movement::TileMap;

fn main() {
    let dir = std::env::args().nth(1).expect("cache dir");
    let mut map = rs2009_server::movement::TerrainMap::open(std::path::Path::new(&dir))
        .expect("terrain map");
    let areas: &[(&str, u16, u16, u8, i32)] = &[
        ("thurgo-area", 2993, 3139, 0, 10),
        ("aris", 3204, 3423, 0, 2),
    ];
    for (label, cx, cy, plane, r) in areas {
        let mut shown = 0;
        for dy in -r..=*r {
            for dx in -r..=*r {
                let (x, y) = ((*cx as i32 + dx) as u16, (*cy as i32 + dy) as u16);
                map.ensure_chunk((x / 64) as i32, (y / 64) as i32);
                let f = map.flags(x, y, *plane);
                if !f.blocked && (dx + dy) % 2 == 0 {
                    println!("{label}\t({x},{y},p{plane})\twalkable");
                    shown += 1;
                }
            }
        }
        println!("{label}\tshown={shown}");
    }
}
