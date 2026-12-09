// Render screenshots of the #57 screens (title login, bank with the real
// 762 frame, shop with 60) for visual verification against the Java look.
use rs2009_client::game::GameState;
use rs2009_client::render::{Font, Screen};
use rs2009_client::sprites::{SpriteCache, LOGO_NAME, TITLE_BG_GROUP};
use rs2009_client::Command;

fn save_png(path: &str, screen: &Screen) {
    let img = image::RgbaImage::from_fn(screen.width as u32, screen.height as u32, |x, y| {
        let px = screen.buf[y as usize * screen.width + x as usize];
        image::Rgba([
            ((px >> 16) & 0xFF) as u8,
            ((px >> 8) & 0xFF) as u8,
            (px & 0xFF) as u8,
            0xFF,
        ])
    });
    img.save(path).expect("save png");
}

fn main() {
    let dir = std::env::args().nth(1).expect("cache dir");
    let out = std::env::args().nth(2).unwrap_or_else(|| ".".into());
    // 1) the title login screen: 956x503 artwork + logo
    let mut sprites = SpriteCache::new(Some(std::path::Path::new(&dir)));
    let bg = sprites.pack(TITLE_BG_GROUP).expect("title bg");
    let logo = sprites.pack_named(LOGO_NAME).expect("logo");
    let mut screen = Screen::new(956, 503);
    rs2009_client::sprites::SpriteCache::draw(&mut screen, &bg, 0, 0, 0);
    rs2009_client::sprites::SpriteCache::draw(&mut screen, &logo, 0, 298, 10);
    save_png(&format!("{out}/login_real.png"), &screen);
    println!("login_real.png");

    // 2) the bank with the real interface-762 frame behind the rows
    let mut game = GameState::new(
        Some(std::path::Path::new(&dir)),
        "Test".into(),
        "tester".into(),
    );
    // teleport near Lumbridge bank-ish and open the panel with some items
    game.bank_open = true;
    for i in 0..8 {
        game.bank.push(rs2009_protocol::packets::InvItemView {
            slot: i,
            item_id: if i % 2 == 0 { 995 } else { 1511 },
            amount: 100 + i as u32,
            name: if i % 2 == 0 {
                "Coins".into()
            } else {
                "Logs".into()
            },
        });
    }
    game.npcs.insert(
        1,
        rs2009_protocol::packets::NpcView {
            index: 1,
            npc_id: 1,
            x: 3222,
            y: 3218,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        },
    );
    let mut screen = Screen::new(1024, 768);
    let mut font = Font::embedded();
    game.draw(&mut screen, &mut font);
    // the right-click context menu over an NPC
    let (nx, ny) = game.project(1024.0, 768.0, 3222, 3218);
    game.build_menu(1024.0, 768.0, nx, ny);
    game.draw_menu(&mut screen, &mut font);
    save_png(&format!("{out}/bank_real.png"), &screen);
    println!("bank_real.png");

    // 3) the tab strip area zoom: draw the HUD alone
    let mut game2 = GameState::new(
        Some(std::path::Path::new(&dir)),
        "Test".into(),
        "tester".into(),
    );
    let mut screen2 = Screen::new(1024, 768);
    game2.draw(&mut screen2, &mut font);
    save_png(&format!("{out}/tabs_real.png"), &screen2);
    println!("tabs_real.png");
    let _ = Command::Walk {
        x: 0,
        y: 0,
        run: false,
    };
}
