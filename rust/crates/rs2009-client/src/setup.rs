//! Native controller for the 530 character designer (interface 771).
//!
//! Page order, panel geometry, labels and image names follow the checked-in
//! widget dump and `CharacterDesign.java` in the original 2009scape server.

use crate::app::{draw_centered, draw_stone_panel, hit_rect};
use crate::models::ModelCache;
use crate::render::{pack, Font, Screen, GOLD, GRAY, WHITE};
use crate::sprites::SpriteCache;
use rs2009_protocol::appearance::{self, CharacterDesign};

const PAGES: [&str; 4] = ["Mouse", "Gender", "Head", "Body"];
const PANEL_W: i32 = 513;
const PANEL_H: i32 = 340;
type Rect = [i32; 4];

#[derive(Debug, Default)]
pub struct Setup {
    pub design: CharacterDesign,
    page: usize,
    colors: usize,
    confirm: bool,
    preview: Option<(CharacterDesign, Screen)>,
}

fn origin(w: usize, h: usize) -> (i32, i32) {
    ((w as i32 - PANEL_W) / 2, (h as i32 - PANEL_H) / 2)
}

fn at((x, y): (i32, i32), [rx, ry, w, h]: Rect) -> Rect {
    [x + rx, y + ry, w, h]
}

impl Setup {
    /// The arrows retain the original keyboard focus behavior in the world;
    /// Enter acts on the current designer page's Next or Yes button.
    pub fn next(&mut self) -> Option<CharacterDesign> {
        if self.confirm {
            Some(self.design)
        } else if self.page == 3 {
            self.confirm = true;
            None
        } else {
            self.set_page(self.page + 1);
            None
        }
    }

    fn set_page(&mut self, page: usize) {
        self.page = page;
        self.colors = usize::from(page == 3);
    }

    fn choices(page: usize) -> [(&'static str, &'static str, usize); 2] {
        if page == 0 {
            [
                ("2 Button", "tutorial_mouse", 1),
                ("1 Button", "tutorial_mouse", 0),
            ]
        } else {
            [("Male", "graphic_1447", 0), ("Female", "graphic_1448", 0)]
        }
    }

    fn styles(&self) -> &'static [(usize, &'static str, i32, i32, i32)] {
        match self.page {
            2 if self.design.gender == 0 => {
                &[(0, "Hair", 48, 201, 239), (1, "Facial Hair", 48, 201, 271)]
            }
            2 => &[(0, "Hair", 48, 201, 239)],
            3 => &[
                (2, "Torso", 22, 140, 100),
                (3, "Arms", 22, 140, 139),
                (4, "Wrists", 22, 140, 177),
                (5, "Legs", 22, 140, 215),
                (6, "Feet", 22, 140, 253),
            ],
            _ => &[],
        }
    }

    fn palette_tabs(&self) -> &'static [(usize, &'static str)] {
        match self.page {
            2 => &[(0, "Hair"), (4, "Skin")],
            3 => &[(1, "Torso"), (2, "Legs"), (3, "Feet")],
            _ => &[],
        }
    }

    fn swatch_rect(index: usize) -> Rect {
        [
            300 + (index % 7) as i32 * 24,
            135 + (index / 7) as i32 * 23,
            20,
            19,
        ]
    }

    fn randomize(&mut self) {
        // Use the same available parts and swatches as the original buttons.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.subsec_nanos()) as usize;
        for (i, &(part, ..)) in self.styles().iter().enumerate() {
            self.design.cycle(part, ((seed >> (i * 4)) & 31) as i16);
        }
        for (i, &(part, _)) in self.palette_tabs().iter().enumerate() {
            let options = appearance::COLORS[part];
            self.design.colors[part] = options[(seed >> (i * 6)) % options.len()];
        }
    }

    pub fn click(
        &mut self,
        width: usize,
        height: usize,
        mouse: (f32, f32),
    ) -> Option<CharacterDesign> {
        let offset = origin(width, height);
        let hit = |rect| hit_rect(at(offset, rect), mouse);
        if self.confirm {
            if hit([116, 180, 100, 25]) {
                return Some(self.design);
            }
            if hit([277, 180, 100, 25]) {
                self.confirm = false;
            }
            return None;
        }
        for page in 0..4 {
            if hit([20 + page as i32 * 48, 34, 48, 47]) {
                self.set_page(page);
                return None;
            }
        }
        if hit([338, 289, 100, 25]) {
            return self.next();
        }
        if self.page != 0 && hit([47, 289, 100, 25]) {
            self.set_page(self.page - 1);
            return None;
        }
        if self.page < 2 {
            for (i, x) in [98, 331].into_iter().enumerate() {
                if hit([x, 116, 86, 70]) {
                    if self.page == 0 {
                        self.design.one_button = i == 1;
                    } else if self.design.gender != i as u8 {
                        self.design.gender = i as u8;
                        self.design.styles = [0; 7];
                    }
                }
            }
            return None;
        }
        if hit([193, 289, 100, 25]) {
            self.randomize();
            return None;
        }
        for &(part, _, left, right, y) in self.styles() {
            for (x, step) in [(left, -1), (right, 1)] {
                if hit([x, y, 30, 25]) {
                    self.design.cycle(part, step);
                    return None;
                }
            }
        }
        for (i, &(part, _)) in self.palette_tabs().iter().enumerate() {
            if hit([293 + i as i32 * 62, 106, 62, 21]) {
                self.colors = part;
                return None;
            }
        }
        for (i, &color) in appearance::COLORS[self.colors].iter().enumerate() {
            if hit(Self::swatch_rect(i)) {
                self.design.colors[self.colors] = color;
                return None;
            }
        }
        None
    }

    pub fn draw(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        sprites: &mut SpriteCache,
        models: &mut ModelCache,
    ) {
        let offset @ (x, y) = origin(screen.width, screen.height);
        let rect = |r| at(offset, r);
        draw_stone_panel(screen, [x + 13, y + 20, 487, 306]);
        sprites.tile_named(screen, "tradebacking", 0, rect([19, 27, 475, 293]));
        draw_centered(screen, font, x + 247, y + 24, 14, GOLD, PAGES[self.page]);
        for (i, (name, sprite, child)) in [
            ("Mouse", "side_icons", 10),
            ("Gender", "graphic_1444", 0),
            ("Head", "graphic_1445", 0),
            ("Body", "graphic_1446", 0),
        ]
        .into_iter()
        .enumerate()
        {
            let r @ [tx, ty, _, _] = rect([20 + i as i32 * 48, 34, 48, 48]);
            if !sprites.draw_named(
                screen,
                "bank_tabs",
                if i == self.page { 2 } else { 3 },
                tx,
                ty,
            ) {
                button(screen, font, r, name, i == self.page);
            }
            sprites.draw_named(screen, sprite, child, tx + 7, ty + 12);
        }
        draw_centered(
            screen,
            font,
            x + 349,
            y + 47,
            11,
            GOLD,
            "All options selected here can be changed",
        );
        draw_centered(
            screen,
            font,
            x + 349,
            y + 61,
            11,
            GOLD,
            "in various locations at a later date.",
        );
        screen.rect_outline(x + 19, y + 81, 480, 245, GRAY);
        if self.page < 2 {
            let prompt = [
                "Please select your style of mouse.",
                "Please select your character gender.",
            ][self.page];
            draw_centered(screen, font, x + 258, y + 85, 13, 0x329900, prompt);
            let active = if self.page == 0 {
                usize::from(self.design.one_button)
            } else {
                usize::from(self.design.gender)
            };
            for (i, ((label, sprite, child), bx)) in Self::choices(self.page)
                .into_iter()
                .zip([98, 331])
                .enumerate()
            {
                let [bx, by, bw, bh] = rect([bx, 116, 86, 70]);
                screen.rect_outline(bx, by, bw, bh, if active == i { GOLD } else { GRAY });
                sprites.draw_named(screen, sprite, child, bx + 25, by + 10);
                draw_centered(screen, font, bx + bw / 2, by + 51, 14, WHITE, label);
                if self.page == 0 {
                    let desc = [
                        "your mouse has at least 2 buttons.",
                        "your mouse has only 1 button.",
                    ][i];
                    draw_centered(
                        screen,
                        font,
                        bx + bw / 2,
                        y + 196,
                        12,
                        GOLD,
                        "Select this option if",
                    );
                    draw_centered(screen, font, bx + bw / 2, y + 212, 12, GOLD, desc);
                }
            }
        } else {
            let preview_x = if self.page == 2 { x + 54 } else { x + 177 };
            let preview_y = if self.page == 2 { y + 95 } else { y + 98 };
            if self
                .preview
                .as_ref()
                .is_none_or(|(previous, _)| *previous != self.design)
            {
                self.preview = models
                    .player_mesh(Some(self.design))
                    .map(|mesh| (self.design, crate::models::design_preview(&mesh.mesh)));
            }
            if let Some((_, preview)) = &self.preview {
                for (i, &color) in preview.buf.iter().enumerate() {
                    if color != 0 {
                        screen.px(
                            preview_x + (i % preview.width) as i32,
                            preview_y + (i / preview.width) as i32,
                            color,
                        );
                    }
                }
            }
            for &(_, name, left, right, row) in self.styles() {
                button(screen, font, rect([left, row, 30, 25]), "<", false);
                button(screen, font, rect([right, row, 30, 25]), ">", false);
                draw_centered(
                    screen,
                    font,
                    x + (left + right + 30) / 2,
                    y + row + 4,
                    13,
                    GOLD,
                    name,
                );
            }
            draw_centered(screen, font, x + 374, y + 85, 13, GOLD, "Colour");
            for (i, &(part, caption)) in self.palette_tabs().iter().enumerate() {
                button(
                    screen,
                    font,
                    rect([293 + i as i32 * 62, 106, 62, 21]),
                    caption,
                    part == self.colors,
                );
            }
            for (i, &id) in appearance::COLORS[self.colors].iter().enumerate() {
                let [sx, sy, sw, sh] = rect(Self::swatch_rect(i));
                let [r, g, b] = crate::models::rs_hsl_to_rgb(appearance::swatch(self.colors, id))
                    .map(|c| (c * 255.0) as u8);
                screen.fill_rect(sx, sy, sw, sh, pack(r, g, b));
                screen.rect_outline(
                    sx,
                    sy,
                    sw,
                    sh,
                    if id == self.design.colors[self.colors] {
                        WHITE
                    } else {
                        GRAY
                    },
                );
            }
            button(screen, font, rect([193, 289, 100, 25]), "Randomise", false);
        }
        if self.page != 0 {
            button(screen, font, rect([47, 289, 100, 25]), "Back", false);
        }
        button(
            screen,
            font,
            rect([338, 289, 100, 25]),
            if self.page == 3 { "Confirm" } else { "Next" },
            true,
        );
        if self.confirm {
            draw_stone_panel(screen, rect([57, 109, 400, 200]));
            draw_centered(
                screen,
                font,
                x + 257,
                y + 142,
                16,
                GOLD,
                "Confirm your changes?",
            );
            button(screen, font, rect([116, 180, 100, 25]), "Yes", true);
            button(screen, font, rect([277, 180, 100, 25]), "No", false);
        }
    }
}

fn button(
    screen: &mut Screen,
    font: &mut Font,
    rect @ [x, y, w, h]: Rect,
    text: &str,
    active: bool,
) {
    draw_stone_panel(screen, rect);
    screen.rect_outline(x, y, w, h, if active { GOLD } else { GRAY });
    draw_centered(screen, font, x + w / 2, y + (h - 13) / 2, 13, GOLD, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn designer_preserves_mouse_gender_style_and_color() {
        let mut setup = Setup::default();
        let (x, y) = origin(1024, 768);
        let click =
            |setup: &mut Setup, sx, sy| setup.click(1024, 768, ((x + sx) as f32, (y + sy) as f32));
        click(&mut setup, 343, 130);
        setup.next();
        click(&mut setup, 343, 130);
        setup.next();
        click(&mut setup, 208, 244);
        click(&mut setup, 308, 141);
        setup.next();
        click(&mut setup, 151, 104);
        assert!(setup.next().is_none(), "Body shows confirmation first");
        let design = click(&mut setup, 128, 185).unwrap();
        assert!(design.one_button);
        assert_eq!(design.gender, 1);
        assert_eq!(design.styles[0], 1);
        assert_eq!(design.styles[2], 1);
        assert_eq!(design.colors[0], appearance::COLORS[0][0]);
        assert!(design.valid());
    }
}
