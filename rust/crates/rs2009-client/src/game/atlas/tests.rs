use super::*;
use rs2009_protocol::cache::{jag_name_hash, terrain_palette_color};
use std::{collections::HashSet, fs, path::Path};

fn open(fixed: bool, w: i32, h: i32) -> GameState {
    let mut game = GameState::new(None, "Test".into(), "tester".into());
    game.options.fixed = fixed;
    let [x, y, _, _] = game.map_button_rect(w);
    let button = ((x + 12) as f32, (y + 10) as f32);
    assert!(!game.atlas_press(w, h, (100.0, 100.0), true));
    assert_eq!(game.minimap_click(w, button.0, button.1), None);
    assert!(game.atlas_press(w, h, button, false));
    assert!(game.atlas.is_none());
    assert!(game.atlas_press(w, h, button, true));
    game
}

#[test]
fn map_button_opens_modal_drag_and_keys_leave_world_unchanged() {
    for (fixed, w, h) in [(false, 640, 480), (true, 765, 503)] {
        let mut game = open(fixed, w, h);
        assert!(game.atlas_press(w, h, (100., 100.), false));
        assert!(game.atlas_press(w, h, (100., 100.), true));
        let atlas = game.atlas.as_mut().unwrap();
        atlas.motion((120., 160.));
        atlas.release();
        atlas.motion((150., 110.));
        assert_eq!(atlas.center, (3212., 3248.));
        let offset = (50., -50.);
        atlas.zoom_at(true, offset);
        assert_eq!(atlas.project(w, h, 3237., 3273.), (w / 2 + 50, h / 2 - 50));
        for _ in 0..9 {
            atlas.zoom_at(false, (0., 0.));
        }
        assert_eq!(atlas.zoom, 0.25);
        atlas.pan(-4000., -4000.);
        assert_eq!(atlas.center, (0., 19260.5));
        game.atlas_key(KeyCode::Home);
        game.atlas_key(KeyCode::PageDown);
        assert_eq!(game.atlas.as_ref().unwrap().center, (3222., 9618.));
        game.atlas_key(KeyCode::PageDown);
        game.atlas_key(KeyCode::PageUp);
        assert_eq!(game.atlas.as_ref().unwrap().plane, 1);
        game.player.x = 5000;
        game.player.plane = 3;
        let click = |game: &mut GameState, i: usize| {
            let (_, [x, y, _, _]) = controls(w)[i];
            assert!(game.atlas_press(w, h, ((x + 2) as f32, (y + 2) as f32), true));
        };
        click(&mut game, 2);
        let atlas = game.atlas.as_ref().unwrap();
        assert_eq!((atlas.center, atlas.plane), ((5000., 3218.), 3));
        click(&mut game, 3);
        assert_eq!(game.atlas.as_ref().unwrap().plane, 0);
        click(&mut game, 5);
        assert!(game.atlas.is_none());
        assert_eq!(game.camera.center_x, 3222.);
        assert!(game.click_marker.is_none());
    }
}

fn finish(atlas: &mut Atlas, screen: &mut Screen, map: &WorldMap) {
    for _ in 0..1000 {
        if !atlas.draw_terrain(screen, map) {
            return;
        }
    }
    panic!("visible map did not finish loading");
}

#[test]
fn map_is_opaque_in_both_renderers_with_a_live_plane_aware_pin() {
    let mut game = open(false, 640, 480);
    let mut screen = Screen::new(640, 480);
    let mut font = Font::embedded();
    finish(game.atlas.as_mut().unwrap(), &mut screen, &game.map);
    for gpu in [false, true] {
        game.mode3d = gpu;
        game.draw(&mut screen, &mut font);
        assert_eq!(screen.buf[240 * 640 + 320], WHITE);
        assert!(screen.buf.iter().all(|&pixel| pixel >> 24 == 255));
        // Lumbridge caption above the marker.
        assert!(screen.buf[213 * 640..231 * 640].iter().any(|&p| p == PAPER));
    }
    if let Ok(path) = std::env::var("RS2009_ATLAS_TEST_PNG") {
        let image = image::RgbImage::from_fn(640, 480, |x, y| {
            let p = screen.buf[(640 * y + x) as usize];
            image::Rgb([(p >> 16) as u8, (p >> 8) as u8, p as u8])
        });
        image.save(path).unwrap();
    }
    game.player.y += 30;
    game.draw(&mut screen, &mut font);
    assert_eq!(screen.buf[180 * 640 + 320], WHITE);
    assert_ne!(screen.buf[240 * 640 + 320], WHITE);
    game.atlas_key(KeyCode::PageUp);
    game.draw(&mut screen, &mut font);
    assert_ne!(screen.buf[180 * 640 + 320], WHITE);
    game.atlas_key(KeyCode::Escape);
    assert!(game.atlas.is_none());
}

#[test]
fn all_scales_cover_the_viewport_and_drop_distant_regions() {
    let mut atlas = Atlas::new(&LocalPlayer::default());
    let mut screen = Screen::new(211, 177);
    let map = WorldMap::default();
    for _ in 0..5 {
        atlas.zoom_at(true, (0., 0.));
    }
    assert_eq!(atlas.zoom, 8.);
    for _ in 0..6 {
        finish(&mut atlas, &mut screen, &map);
        for row in screen.buf.chunks(211).skip(40).take(97) {
            assert!(row.iter().all(|&p| (p >> 8) & 255 > 80));
        }
        assert!(atlas.regions.contains_key(&(50, 50)));
        atlas.zoom_at(false, (0., 0.));
    }
    atlas.pan(10000., -10000.);
    finish(&mut atlas, &mut screen, &map);
    assert!(!atlas.regions.contains_key(&(50, 50)));
    atlas.pan(100000., -100000.);
    finish(&mut atlas, &mut screen, &map);
    assert_eq!(atlas.center, (LIMIT, LIMIT));
}

// Construct an uncompressed JS5 cache with a named m50_50 and l50_50.
// Exercise the actual table, sector chain and map decoders in ordinary CI.
fn fixture(root: &Path) {
    let mut dat = vec![0; 520];
    let mut store = |index: u8, groups: Vec<(u16, Vec<u8>)>| {
        let mut idx = Vec::new();
        for (id, payload) in groups {
            let mut container = vec![0];
            container.extend((payload.len() as u32).to_be_bytes());
            container.extend(payload);
            idx.resize(6 * id as usize, 0);
            idx.extend(&(container.len() as u32).to_be_bytes()[1..]);
            idx.extend(&((dat.len() / 520) as u32).to_be_bytes()[1..]);
            for (i, part) in container.chunks(512).enumerate() {
                let end = dat.len() + 520;
                dat.extend(id.to_be_bytes());
                dat.extend((i as u16).to_be_bytes());
                dat.extend(&((end / 520) as u32).to_be_bytes()[1..]);
                dat.push(index);
                dat.extend(part);
                dat.resize(end, 0);
            }
        }
        fs::write(root.join(format!("main_file_cache.idx{index}")), idx).unwrap();
    };
    let mut table = vec![5, 1, 0, 2, 0, 0, 0, 1];
    for name in ["m50_50", "l50_50"] {
        table.extend(jag_name_hash(name).to_be_bytes());
    }
    table.extend([0; 20]);
    store(255, vec![(5, table)]);
    let mut tiles = vec![0; 64 * 64 * 4];
    tiles.splice(64 * 64 + 1..64 * 64 + 1, [51, 85]); // bridge, underlay 4
    tiles.splice(0..0, [82]); // southwest corner, underlay 1
    store(5, vec![(0, tiles), (1, vec![1, 65, 0, 0, 0])]); // wall one tile east
    fs::write(root.join("main_file_cache.dat2"), dat).unwrap();
}

#[test]
fn index_five_terrain_bridge_and_wall_keep_their_orientation() {
    let dir = std::env::temp_dir().join(format!(
        "rs2009-atlas-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fixture(&dir);
    let map = WorldMap::open(Some(&dir));
    let mut atlas = Atlas::new(&LocalPlayer::default());
    atlas.center = (3200., 3200.);
    let mut screen = Screen::new(128, 160);
    for _ in 0..2 {
        finish(&mut atlas, &mut screen, &map);
        let color = |id| {
            let (r, g, b) = terrain_palette_color(id, 0);
            pack(r, g, b)
        };
        let step = atlas.zoom as usize;
        assert_eq!(screen.buf[80 * 128 + 64], color(1));
        assert_eq!(screen.buf[(80 - step) * 128 + 64], color(4));
        assert_eq!(screen.buf[80 * 128 + 64 + step], pack(57, 46, 39));
        atlas.zoom_at(false, (0., 0.));
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "requires a local 530 cache in RS2009_CACHE"]
fn local_530_atlas() {
    let root = std::env::var("RS2009_CACHE").unwrap();
    let map = WorldMap::open(Some(Path::new(&root)));
    assert!(map.atlas_source().is_some());
    let mut screen = Screen::new(640, 480);
    let mut atlas = Atlas::new(&LocalPlayer::default());
    for (x, y) in [(3222, 3218), (2965, 3378), (3104, 9504)] {
        atlas.center = (x as f32, y as f32);
        finish(&mut atlas, &mut screen, &map);
        let region = &atlas.regions[&(x / 64, y / 64)];
        assert!(region.iter().collect::<HashSet<_>>().len() > 3);
    }
}
