//! Native cape shop. The single highlighted row buys the pair, including when
//! the click lands on the right side normally used for a batch of ten.
use super::{Command, GameState, ShopEntryView};
use crate::{
    app::draw_centered,
    render::{pack, Font, Screen, GOLD, WHITE},
};
use rs2009_protocol::capes::{self, Requirement};

/// The local crest rises above the player in both renderers, including when
/// the cache has no skeleton for the selected skill's action sequence.
pub(super) struct Emote {
    id: u16,
    progress: f32,
}

impl Emote {
    pub(super) fn new(id: u16) -> Option<Self> {
        capes::worn(id)?;
        Some(Self { id, progress: 0.0 })
    }

    pub(super) fn finished(&mut self, delta_ms: f32) -> bool {
        self.progress += delta_ms.max(0.0) / 1800.0;
        self.progress >= 1.0
    }

    pub(super) fn draw(&self, screen: &mut Screen, x: i32, top: i32) {
        let t = self.progress;
        let radius = (t * std::f32::consts::PI).sin().sqrt() * 21.0;
        let y = top - 12 - (22.0 * (2.0 - t) * t) as i32;
        let size = (radius * 1.5) as i32;
        icon(screen, self.id, [x - size / 2, y - size / 2, size, size]);
        for i in 0..8 {
            let angle = (i as f32 / 8.0 + t * 0.75) * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            let sx = x + (radius * cos) as i32;
            let sy = y + (radius * sin) as i32;
            let r = if i % 2 == 0 { 2 } else { 1 };
            screen.line(sx - r, sy, sx + r, sy, GOLD);
            screen.line(sx, sy - r, sx, sy + r, GOLD);
            screen.px(sx, sy, WHITE);
        }
    }
}

impl GameState {
    pub(super) fn cape_offer(&self) -> Option<(u16, &ShopEntryView)> {
        let (npc, entries) = self.shop.as_ref()?;
        let [entry] = entries.as_slice() else {
            return None;
        };
        capes::worn(entry.item_id)?;
        Some((*npc, entry))
    }
    pub(super) fn click_cape(&self, screen_w: i32, x: i32, y: i32) -> Option<Command> {
        let (index, entry) = self.cape_offer()?;
        let (left, top, w, _) = Self::bank_rect(screen_w);
        if !(left + 6..left + w - 6).contains(&x) || !(top + 26..top + 84).contains(&y) {
            return None;
        }
        Some(Command::ShopAction {
            npc_index: index,
            item: entry.item_id,
            amount: 1,
            buy: true,
        })
    }
    pub(super) fn draw_cape_shop(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        entry: &ShopEntryView,
        x: i32,
        y: i32,
        w: i32,
    ) {
        let Some(c) = capes::worn(entry.item_id) else {
            return;
        };
        let mid = x + w / 2;
        draw_centered(
            screen,
            font,
            mid,
            y + 6,
            13,
            GOLD,
            "Capes of accomplishment",
        );
        screen.blend_rect(x + 6, y + 26, w - 12, 58, pack(99, 71, 36), 180);
        screen.rect_outline(x + 6, y + 26, w - 12, 58, GOLD);
        self.item_icons.draw(
            screen,
            font,
            entry.item_id,
            1,
            &entry.name,
            [x + 10, y + 40, 34, 31],
            false,
        );
        self.item_icons.draw(
            screen,
            font,
            c.hood(),
            1,
            c.hood_name,
            [x + w - 44, y + 40, 34, 31],
            false,
        );
        draw_centered(screen, font, mid, y + 32, 12, WHITE, &entry.name);
        draw_centered(screen, font, mid, y + 48, 11, WHITE, "+ matching hood");
        draw_centered(
            screen,
            font,
            mid,
            y + 64,
            12,
            GOLD,
            &format!("Buy · {} gp", entry.price),
        );
        draw_centered(screen, font, mid, y + 104, 12, GOLD, c.seller);
        let perk = match c.requirement {
            Requirement::Skill(_) => "Boost your skill to level 100.",
            Requirement::Max => "Boost all skills to level 100.",
            Requirement::Quest => "Restore up to 20 run energy.",
            Requirement::Diaries => "Restore up to 10 prayer points.",
        };
        for (i, line) in [
            "Wear the cape and choose",
            "Skillcape in the Emotes tab.",
            perk,
            "Usable once per minute.",
        ]
        .iter()
        .enumerate()
        {
            draw_centered(screen, font, mid, y + 132 + 18 * i as i32, 11, WHITE, line);
        }
        draw_centered(screen, font, mid, y + 275, 11, GOLD, "Esc to close");
    }
}

/// Original small silhouettes for capes and hoods when the cache lacks art.
pub(crate) fn icon(screen: &mut Screen, id: u16, [x, y, w, h]: [i32; 4]) {
    let Some(cape) = capes::item(id) else { return };
    let color = match cape.requirement {
        Requirement::Max => pack(170, 45, 44),
        Requirement::Diaries => pack(54, 143, 131),
        Requirement::Quest => pack(91, 134, 181),
        Requirement::Skill(i) => pack(
            70 + (i * 17 % 130) as u8,
            55 + (i * 41 % 125) as u8,
            65 + (i * 73 % 120) as u8,
        ),
    };
    let trim = if cape.trimmed() == Some(id) || id == capes::MAX {
        GOLD
    } else {
        pack(204, 189, 168)
    };
    let size = w.min(h).min(31) - 2;
    for row in 0..size {
        let v = row * 16 / size;
        for col in 0..size {
            let u = ((col * 2 + 1 - size) * 8 / size).abs();
            let pixel = if id == cape.hood() {
                let edge = if v < 4 { 3 + v } else { 6 };
                if v == 15 || u > edge {
                    continue;
                }
                if u == edge || v == 0 || v == 14 {
                    trim
                } else if (5..=12).contains(&v) && u < 4 {
                    pack(36, 25, 23)
                } else {
                    color
                }
            } else {
                let edge = 3 + v / 4;
                if u > edge {
                    continue;
                }
                if u == edge || v == 0 || v >= 14 {
                    trim
                } else if u + (v - 7).abs() < 3 {
                    GOLD
                } else if u == edge - 1 {
                    pack(54, 39, 37)
                } else {
                    color
                }
            };
            screen.px(x + (w - size) / 2 + col, y + (h - size) / 2 + row, pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cape_emote_animates_without_a_cache_and_finishes() {
        let mut emote = Emote::new(9748).unwrap();
        let mut a = Screen::new(96, 96);
        let mut b = Screen::new(96, 96);
        assert!(!emote.finished(300.0));
        emote.draw(&mut a, 48, 85);
        assert!(!emote.finished(600.0));
        emote.draw(&mut b, 48, 85);
        assert_ne!(a.buf, b.buf);
        assert!(b.buf.contains(&GOLD));
        assert!(emote.finished(900.0));
        assert!(Emote::new(9749).is_none());
    }

    #[test]
    fn cape_boost_is_visible_without_a_level_up_or_extra_total_level() {
        let mut game = GameState::new(None, "test".into(), "user".into());
        // Load the saved book first. The next real XP award reaches 99.
        for skill in 0..24 {
            game.handle_event(super::super::SessionEvent::Skill {
                skill,
                level: 98,
                xp: 13_034_430,
            });
        }
        assert_eq!(game.level_up, None);
        for level in [99, 100] {
            game.level_up = None;
            for skill in 0..24 {
                game.handle_event(super::super::SessionEvent::Skill {
                    skill,
                    level,
                    xp: 13_034_431,
                });
            }
            assert_eq!(game.total_level(), 2376);
            assert_eq!(game.skill(0).level, level);
            assert_eq!(game.level_up.is_some(), level == 99);
        }
    }

    #[test]
    fn capes_shop_shows_distinct_matching_gear_and_respects_buy_bounds() {
        let mut game = GameState::new(None, "test".into(), "user".into());
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        let (x, y, w, _) = GameState::bank_rect(765);
        for c in capes::CAPES {
            game.shop = Some((
                5,
                vec![ShopEntryView {
                    item_id: c.base,
                    amount: 1,
                    price: c.price(),
                    name: c.name.into(),
                }],
            ));
            game.draw_overlays(&mut screen, &mut font);
            assert_eq!(
                game.click_shop(765., (x + 12) as f32, (y + 25) as f32),
                None
            );
            assert_eq!(
                game.click_shop(765., (x + w - 7) as f32, (y + 83) as f32),
                Some(Command::ShopAction {
                    npc_index: 5,
                    item: c.base,
                    amount: 1,
                    buy: true
                })
            );
            assert_eq!(
                game.click_shop(765., (x + 12) as f32, (y + 84) as f32),
                None
            );
            let art = |id| {
                let mut s = Screen::new(32, 32);
                icon(&mut s, id, [0, 0, 32, 32]);
                s.buf
            };
            assert_ne!(art(c.base), art(c.hood()));
        }
    }
}
