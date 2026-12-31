//! Full-screen world map. Its north-up projection is independent of both
//! gameplay cameras. Input stays local, including clicks on empty map space.
mod terrain;

use super::{GameState, LocalPlayer};
use crate::{
    app::{draw_centered, draw_stone_panel, hit_rect},
    render::{pack, Font, Screen, BLACK, WHITE},
    world::WorldMap,
};
use std::collections::HashMap;
use winit::keyboard::KeyCode;

const DEPTH: f32 = 6400.0; // Surface-to-dungeon ladder offset (Tutorial Island, etc.)
const LIMIT: f32 = u16::MAX as f32;
const PIN: u32 = pack(255, 204, 68);
const PAPER: u32 = pack(255, 235, 185);
const BAR: i32 = 40;
type Point = (f32, f32);

#[derive(Clone, Copy)]
enum Action {
    Zoom(bool),
    Center,
    Plane,
    Depth,
    Close,
}

fn controls(w: i32) -> [(Action, [i32; 4]); 6] {
    use Action::*;
    [
        (Zoom(false), [w - 409, 7, 28, 26]),
        (Zoom(true), [w - 377, 7, 28, 26]),
        (Center, [w - 343, 7, 81, 26]),
        (Plane, [w - 256, 7, 78, 26]),
        (Depth, [w - 172, 7, 94, 26]),
        (Close, [w - 72, 7, 64, 26]),
    ]
}

pub(crate) struct Atlas {
    center: Point,
    plane: u8,
    zoom: f32,
    drag: Option<Point>,
    objective: Option<&'static rs2009_protocol::adventures::Step>,
    // One plane and zoom, limited to currently visible regions.
    regions: HashMap<(i32, i32), Vec<u32>>,
}

impl GameState {
    pub(crate) fn atlas_press(&mut self, w: i32, h: i32, mouse: Point, left: bool) -> bool {
        let Some(atlas) = &mut self.atlas else {
            if self.exchange.open
                || self.menu.is_some()
                || !hit_rect(self.map_button_rect(w), mouse)
            {
                return false;
            }
            if left {
                self.atlas = Some(Atlas::new(&self.player));
            }
            return true;
        };
        if left {
            if let Some((action, _)) = controls(w).into_iter().find(|(_, r)| hit_rect(*r, mouse)) {
                self.atlas_action(action);
            } else if (BAR..h - BAR).contains(&(mouse.1 as i32)) {
                atlas.drag = Some(mouse);
            }
        }
        true
    }

    pub(crate) fn atlas_key(&mut self, key: KeyCode) {
        let Some(atlas) = &mut self.atlas else { return };
        use KeyCode::*;
        match key {
            Escape => self.atlas_action(Action::Close),
            Home => self.atlas_action(Action::Center),
            PageUp => self.atlas_action(Action::Plane),
            PageDown => self.atlas_action(Action::Depth),
            Equal | NumpadAdd => self.atlas_action(Action::Zoom(true)),
            Minus | NumpadSubtract => self.atlas_action(Action::Zoom(false)),
            ArrowLeft => atlas.pan(-48.0, 0.0),
            ArrowRight => atlas.pan(48.0, 0.0),
            ArrowUp => atlas.pan(0.0, -48.0),
            ArrowDown => atlas.pan(0.0, 48.0),
            _ => (),
        }
    }

    fn atlas_action(&mut self, action: Action) {
        let Some(atlas) = &mut self.atlas else { return };
        atlas.drag = None;
        match action {
            Action::Zoom(up) => atlas.zoom_at(up, (0.0, 0.0)),
            Action::Close => self.atlas = None,
            Action::Center => {
                atlas.center = (self.player.x.into(), self.player.y.into());
                atlas.set_plane(self.player.plane);
            }
            Action::Plane => atlas.set_plane((atlas.plane + 1) % 4),
            Action::Depth => {
                atlas.center.1 += if atlas.center.1 < DEPTH {
                    DEPTH
                } else {
                    -DEPTH
                };
            }
        }
    }
}

impl Atlas {
    pub(super) fn objective(
        player: &LocalPlayer,
        step: &'static rs2009_protocol::adventures::Step,
    ) -> Self {
        Self {
            center: (step.x.into(), step.y.into()),
            plane: 0,
            objective: Some(step),
            ..Self::new(player)
        }
    }
    fn new(player: &LocalPlayer) -> Self {
        Self {
            center: (player.x.into(), player.y.into()),
            plane: player.plane.min(3),
            zoom: 2.0,
            drag: None,
            objective: None,
            regions: HashMap::new(),
        }
    }

    fn set_plane(&mut self, plane: u8) {
        if self.plane != plane {
            self.plane = plane.min(3);
            self.regions.clear();
        }
    }

    fn pan(&mut self, dx: f32, dy: f32) {
        self.center.0 = (self.center.0 + dx / self.zoom).clamp(0.0, LIMIT);
        self.center.1 = (self.center.1 - dy / self.zoom).clamp(0.0, LIMIT);
    }

    pub(crate) fn motion(&mut self, mouse: Point) {
        if let Some(last) = self.drag {
            self.pan(last.0 - mouse.0, last.1 - mouse.1);
            self.drag = Some(mouse);
        }
    }

    pub(crate) fn release(&mut self) {
        self.drag = None;
    }

    // Keep the same tile under the pointer as the scale changes.
    pub(crate) fn zoom_at(&mut self, up: bool, offset: Point) {
        let old = self.zoom;
        self.zoom = (old * if up { 2.0 } else { 0.5 }).clamp(0.25, 8.0);
        if self.zoom != old {
            let factor = self.zoom / old - 1.0;
            self.pan(offset.0 * factor, offset.1 * factor);
            self.regions.clear();
        }
    }

    fn project(&self, w: i32, h: i32, x: f32, y: f32) -> (i32, i32) {
        (
            w / 2 + ((x - self.center.0) * self.zoom).round() as i32,
            h / 2 + ((self.center.1 - y) * self.zoom).round() as i32,
        )
    }

    pub(super) fn draw(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        map: &WorldMap,
        player: &LocalPlayer,
        mouse: Point,
    ) {
        let (w, h) = (screen.width as i32, screen.height as i32);
        let loading = self.draw_terrain(screen, map);
        self.draw_places(screen, font);
        if let Some(s) = self.objective.filter(|_| self.plane == 0) {
            let (x, y) = self.project(w, h, s.x.into(), s.y.into());
            let c = pack(85, 232, 236);
            screen.rect_outline(x - 7, y - 7, 15, 15, BLACK);
            screen.rect_outline(x - 6, y - 6, 13, 13, c);
            let half = font.width(14, s.label) / 2 + 9;
            screen.blend_rect(x - half, y + 10, 2 * half, 22, BLACK, 232);
            draw_centered(screen, font, x, y + 13, 14, c, s.label);
        }
        if self.plane == player.plane {
            let (x, y) = self.project(w, h, player.x.into(), player.y.into());
            for d in -7i32..=7 {
                let half = 7 - d.abs();
                screen.fill_rect(x - half, y + d, 2 * half + 1, 1, PIN);
                screen.px(x - half, y + d, BLACK);
                screen.px(x + half, y + d, BLACK);
            }
            screen.fill_rect(x - 2, y - 2, 5, 5, BLACK);
            screen.fill_rect(x - 1, y - 1, 3, 3, WHITE);
        }
        draw_stone_panel(screen, [0, 0, w, BAR]);
        draw_stone_panel(screen, [0, h - BAR, w, BAR]);
        font.draw(screen, 14, 9, 16, PIN, true, "World map");
        font.draw(
            screen,
            123,
            11,
            13,
            PAPER,
            false,
            &format!("{}%", (self.zoom * 100.0) as i32),
        );
        // The map is always north up, regardless of the 3D camera's yaw.
        screen.line(188, 13, 188, 28, PIN);
        screen.line(188, 12, 183, 19, PIN);
        screen.line(188, 12, 193, 19, PIN);
        font.draw(screen, 199, 11, 13, PIN, true, "N");
        let plane = format!("Plane {}", self.plane);
        for (action, rect @ [x, y, width, height]) in controls(w) {
            let label = match action {
                Action::Zoom(true) => "+",
                Action::Zoom(false) => "-",
                Action::Center => "Find me",
                Action::Plane => &plane,
                Action::Depth if self.center.1 < DEPTH => "Dungeons",
                Action::Depth => "Surface",
                Action::Close => "Close",
            };
            let hover = hit_rect(rect, mouse);
            screen.fill_rect(
                x,
                y,
                width,
                height,
                if hover {
                    pack(112, 84, 45)
                } else {
                    pack(46, 37, 27)
                },
            );
            screen.rect_outline(
                x,
                y,
                width,
                height,
                if hover { PIN } else { pack(161, 132, 85) },
            );
            draw_centered(screen, font, x + width / 2, y + 4, 13, PAPER, label);
        }
        let status = if loading {
            "Loading terrain..."
        } else if map.atlas_source().is_none() {
            "Procedural terrain"
        } else {
            "Drag to pan  /  Scroll to zoom"
        };
        let position = format!(
            "You  {}, {}  P{}    |    Centre  {:.0}, {:.0}",
            player.x, player.y, player.plane, self.center.0, self.center.1
        );
        font.draw(screen, 14, h - 29, 13, PAPER, false, &position);
        let scale = format!("{} tiles", (64.0 / self.zoom) as i32);
        draw_centered(screen, font, w / 2 + 36, h - 34, 11, PAPER, &scale);
        let x = w / 2 + 4;
        screen.line(x, h - 12, x + 64, h - 12, PAPER);
        for i in 0..=4 {
            screen.line(x + 16 * i, h - 17, x + 16 * i, h - 12, PAPER);
        }
        let text_w = font.width(13, status);
        font.draw(screen, w - text_w - 14, h - 29, 13, PIN, false, status);
    }

    fn draw_places(&self, screen: &mut Screen, font: &mut Font) {
        use rs2009_protocol::magic::{Effect, SPELLS, STANDARD};
        let towns = SPELLS.iter().filter_map(|spell| match spell.effect {
            Effect::Teleport(x, y) if spell.book == STANDARD => Some((spell.name, x, y)),
            _ => None,
        });
        let (w, h) = (screen.width as i32, screen.height as i32);
        let mut used = Vec::new();
        for (name, tx, ty) in towns.chain(PLACES.iter().copied()) {
            let (x, y) = self.project(w, h, tx.into(), ty.into());
            if !(0..w).contains(&x) || !(BAR + 26..h - BAR).contains(&y) {
                continue;
            }
            let half = font.width(13, name) / 2 + 5;
            if x < half
                || x + half >= w
                || used.iter().any(|&(a, b, c): &(i32, i32, i32)| {
                    (y - b).abs() < 26 && (x - a).abs() < half + c
                })
            {
                continue;
            }
            used.push((x, y, half));
            screen.fill_rect(x - 2, y - 2, 5, 5, BLACK);
            screen.fill_rect(x - 1, y - 1, 3, 3, PAPER);
            screen.blend_rect(x - half, y - 25, 2 * half, 19, BLACK, 155);
            draw_centered(screen, font, x, y - 24, 13, PAPER, name);
        }
    }
}

// Index 5 stores terrain and loc ids, without town captions. Use native
// travel, tutorial and Slayer destinations alongside the teleport catalogue.
const PLACES: &[(&str, u16, u16)] = &[
    ("Al Kharid", 3278, 3212),
    ("Port Sarim", 3039, 3193),
    ("Karamja", 2954, 3156),
    ("Grand Exchange", 3183, 3508),
    ("Edgeville", 3131, 3508),
    ("Taverley", 2893, 3465),
    ("Rimmington", 2953, 3224),
    ("Catherby", 2797, 3414),
    ("Rellekka", 2621, 3687),
    ("Brimhaven", 2760, 3238),
    ("Grand Tree", 2465, 3501),
    ("Tree Gnome Village", 2541, 3170),
    ("Port Khazard", 2674, 3144),
    ("Port Phasmatys", 3702, 3502),
    ("Port Tyras", 2143, 3122),
    ("Mos Le'Harmless", 3671, 2933),
    ("Lunar Isle", 2130, 3899),
    ("Pirates' Cove", 2213, 3794),
    ("Feldip Hills", 2544, 2970),
    ("Shantay Pass", 3308, 3110),
    ("Uzer", 3469, 3113),
    ("Nardah", 3401, 2916),
    ("Pollnivneach", 3358, 2971),
    ("Sophanem", 3285, 2813),
    ("Barbarian Village", 3111, 3409),
    ("Champions' Guild", 3204, 3342),
    ("Digsite", 3321, 3427),
    ("Slayer Tower", 3434, 3537),
    ("Lumbridge Swamp", 3195, 3159),
    ("Wizards' Tower", 3114, 3170),
    ("Tutorial Island", 3104, 3104),
    ("Tutorial mine", 3104, 9504),
    ("Edgeville Dungeon", 3098, 9882),
    ("Pollnivneach cavern", 3359, 9354),
    ("Smoke Dungeon", 3206, 9379),
    ("Fremennik Slayer Dungeon", 2807, 10002),
    ("Cave horror lair", 3748, 9373),
];

#[cfg(test)]
mod tests;
