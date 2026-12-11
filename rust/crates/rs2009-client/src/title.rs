//! Native login controls for the RT4 `loginscreen` (interface 744).
//! The local account store uses one form for existing and new accounts.

use crate::app::{draw_centered, draw_stone_panel, hit_rect, LoginState};
use crate::render::{pack, Font, Screen, DARK, GOLD, WHITE};
use crate::sprites::{SpriteCache, LOGO_NAME, TITLE_BG_GROUP};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Open { new_user: bool },
    Focus { password: bool },
    Submit,
    Back,
    Volume(u32),
    Quit,
}

fn layout(w: usize, h: usize) -> (i32, i32) {
    // The 256px menu layer is centered with a +50px vertical offset (744:134).
    (w as i32 / 2, (h as i32 - 256) / 2 + 50)
}

fn region(cx: i32, y: i32, w: i32, h: i32) -> [i32; 4] {
    [cx - w / 2, y, w, h]
}

pub(crate) fn click(w: usize, h: usize, form: bool, mouse: (f32, f32)) -> Option<Action> {
    let (cx, y) = layout(w, h);
    let hit = |dy, w, h| hit_rect(region(cx, y + dy, w, h), mouse);
    if form {
        if hit(87, 179, 34) {
            Some(Action::Focus { password: false })
        } else if hit(149, 179, 34) {
            Some(Action::Focus { password: true })
        } else if hit(194, 184, 22) {
            Some(Action::Submit)
        } else if hit(233, 184, 20) {
            Some(Action::Back)
        } else {
            None
        }
    } else if hit(0, 180, 30) {
        Some(Action::Open { new_user: false })
    } else if hit(32, 180, 32) {
        Some(Action::Open { new_user: true })
    } else if hit(209, 154, 29) {
        let volume_step = ((mouse.0 as i32 - cx + 77) / 22).clamp(0, 6);
        Some(Action::Volume((volume_step * 100 / 6) as u32))
    } else if hit(238, 180, 18) {
        Some(Action::Quit)
    } else {
        None
    }
}

pub(crate) fn draw(
    screen: &mut Screen,
    font: &mut Font,
    sprites: &mut SpriteCache,
    login: &LoginState,
    connecting: bool,
    volume: u32,
    mouse: (f32, f32),
) {
    let (cx, y) = layout(screen.width, screen.height);
    screen.clear(DARK);
    // TitleScreen.java uses a height-scaled, centered 956:503 image.
    if let Some(pack) = sprites
        .pack_named("titlebg")
        .or_else(|| sprites.pack(TITLE_BG_GROUP))
    {
        let h = screen.height as i32;
        let w = h * 956 / 503;
        sprites.blit_region(screen, &pack, 0, region(cx, 0, w, h), false);
    }
    if let Some(logo) = sprites.pack_named(LOGO_NAME) {
        if let Some(child) = logo.children.first() {
            SpriteCache::draw(
                screen,
                &logo,
                0,
                cx - i32::from(child.width) / 2,
                (screen.height as i32 * 2011 / 16384 - 61).max(12),
            );
        }
    } else {
        draw_centered(screen, font, cx, (y - 92).max(18), 36, GOLD, "2009Scape");
    }
    let panel = region(cx, y - 14, 222, 282);
    draw_stone_panel(screen, panel);
    sprites.tile_named(screen, "tradebacking", 0, region(cx, y - 8, 210, 270));
    let hover = |dy, w, h| hit_rect(region(cx, y + dy, w, h), mouse);
    let ink = pack(70, 30, 0);
    let link = pack(102, 51, 0);
    let label = |screen: &mut Screen, font: &mut Font, dy, text, clickable| {
        let color = if clickable && hover(dy, 180, 22) {
            WHITE
        } else if clickable {
            link
        } else {
            ink
        };
        draw_centered(screen, font, cx, y + dy, 14, color, text);
    };
    if login.form_open {
        label(
            screen,
            font,
            0,
            if login.new_user {
                "Create Account"
            } else {
                "Please Log In"
            },
            false,
        );
        label(screen, font, 70, "Username:", false);
        label(screen, font, 130, "Password:", false);
        let masked = login.masked_password();
        for (password, dy, value) in [
            (false, 87, login.username.as_str()),
            (true, 149, masked.as_str()),
        ] {
            let [x, fy, w, h] = region(cx, y + dy, 180, 34);
            if !sprites.draw_named(screen, "graphic_1398", 0, cx - 26, fy) {
                screen.fill_rect(x, fy, w, h, pack(201, 181, 143));
            }
            sprites.draw_named(screen, "graphic_1397", 0, cx - 92, fy);
            sprites.draw_named(screen, "graphic_1397", 0, cx + 26, fy);
            if login.focus_password == password {
                screen.rect_outline(x + 4, fy + 5, w - 8, h - 10, link);
            }
            let text = font.fit_prefix(14, false, value, w - 18);
            draw_centered(screen, font, cx, fy + 9, 14, ink, text);
        }
        label(
            screen,
            font,
            194,
            if connecting {
                "Logging In - Please Wait"
            } else {
                "Log In"
            },
            !connecting,
        );
        label(screen, font, 233, "Main Menu", !connecting);
        if !login.status.is_empty() && !connecting {
            let text = font.fit_prefix(12, false, &login.status, 199);
            draw_centered(screen, font, cx, y + 34, 12, ink, text);
        }
    } else {
        for (dy, heading, subheading) in [
            (0, "Log In", "(Existing User)"),
            (32, "Create Account", "(New User)"),
        ] {
            label(screen, font, dy, heading, true);
            draw_centered(screen, font, cx, y + dy + 16, 10, ink, subheading);
        }
        label(screen, font, 204, "Music Volume", false);
        for i in 0..7 {
            let bx = cx - 77 + 22 * i;
            let sprite = match i {
                0 => "graphic_1252",
                6 => "graphic_1255",
                _ => "graphic_1254",
            };
            if !sprites.draw_named(screen, sprite, 0, bx, y + 215) {
                screen.rect_outline(bx + 2, y + 218, 18, 15, ink);
            }
            if volume as i32 * 6 / 100 >= i {
                screen.fill_rect(bx + 7, y + 222, 8, 6, link);
            }
        }
        label(screen, font, 238, "Quit", true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_navigation_uses_744_menu_and_field_regions() {
        let (x, y) = layout(1024, 768);
        let click_at = |form, dy| click(1024, 768, form, (x as f32, (y + dy) as f32));
        assert_eq!(click_at(false, 6), Some(Action::Open { new_user: false }));
        assert_eq!(click_at(false, 40), Some(Action::Open { new_user: true }));
        assert_eq!(click_at(true, 160), Some(Action::Focus { password: true }));
        assert_eq!(click_at(true, 200), Some(Action::Submit));
        assert_eq!(click_at(true, 235), Some(Action::Back));
    }
}
