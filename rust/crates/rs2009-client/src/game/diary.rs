//! The achievement diary is a second page of the native quest tab.
use super::{Command, Font, GameState, Screen, BLACK, CYAN, GOLD, GRAY, GREEN, WHITE};
use rs2009_protocol::diary::{Area, TIERS};

#[derive(Default)]
pub(super) struct Panel {
    pub(super) areas: Vec<Area>,
    pub(super) open: bool,
    page: usize,
    pub(super) offset: usize,
    pub(super) selection: Option<u8>,
    pub(super) detail_page: usize,
    // Font wrapping is resolved during rendering; input uses that same layout.
    pub(super) detail_pages: std::cell::Cell<usize>,
}

const WIDTH: i32 = 426;
const TOP: i32 = 28;
const HEADER: i32 = 50;
const ROW: i32 = 63;
const HEIGHT: i32 = HEADER + 4 * ROW + 4;

impl GameState {
    pub(crate) fn journal_press(
        &mut self,
        width: i32,
        mouse: (f32, f32),
        right: bool,
    ) -> (bool, Option<Command>) {
        if !self.quest_open {
            return (false, None);
        }
        let panel = &mut self.quests_diary;
        let (x, y, w, h) = if panel.open {
            ((width - WIDTH) / 2, TOP, WIDTH, HEIGHT)
        } else {
            Self::quest_rect(width)
        };
        let (dx, dy) = (mouse.0 as i32 - x, mouse.1 as i32 - y);
        if !(0..w).contains(&dx) || !(0..h).contains(&dy) {
            return (false, None);
        }
        if right || (panel.open && panel.areas.is_empty()) {
            return (true, None);
        }
        if !panel.open {
            if dx >= w - 85 && dy < 24 && !panel.areas.is_empty() {
                panel.open = true;
            } else {
                self.quest_press(dx, dy);
            }
        } else if dy < 26 {
            let n = panel.areas.len();
            if dx < 96 {
                panel.open = false;
            } else if dx >= w - 65 {
                panel.page = (panel.page + 1) % n;
            } else if dx >= 100 && dx < 165 {
                panel.page = (panel.page + n - 1) % n;
            }
        } else if dy >= HEADER && dx >= w - 90 {
            let idx = ((dy - HEADER) / ROW) as usize;
            let area = &panel.areas[panel.page];
            if let Some(tier) = area.tiers.get(idx) {
                if tier.complete() && !tier.claimed && area.tiers[..idx].iter().all(|t| t.claimed) {
                    return (true, Some(Command::ClaimDiary(tier.id)));
                }
            }
        }
        (true, None)
    }

    pub(super) fn draw_diaries(&self, screen: &mut Screen, font: &mut Font) {
        let panel = &self.quests_diary;
        let Some(area) = panel.areas.get(panel.page) else {
            return;
        };
        let x = (screen.width as i32 - WIDTH) / 2;
        screen.blend_rect(x, TOP, WIDTH, HEIGHT, BLACK, 235);
        screen.rect_outline(x, TOP, WIDTH, HEIGHT, GOLD);
        font.draw(screen, x + 10, TOP + 6, 13, CYAN, true, "< Quests");
        font.draw(screen, x + 102, TOP + 6, 13, CYAN, true, "< Prev");
        font.draw(screen, x + WIDTH - 58, TOP + 6, 13, CYAN, true, "Next >");
        let title = format!("{}  {}/{}", area.name, panel.page + 1, panel.areas.len());
        font.draw(screen, x + 170, TOP + 5, 14, GOLD, true, &title);
        font.draw(
            screen,
            x + 10,
            TOP + 28,
            12,
            GRAY,
            false,
            "Perform local tasks here. Claim tiers in order.",
        );
        for (i, tier) in area.tiers.iter().enumerate() {
            let y = TOP + HEADER + i as i32 * ROW;
            screen.rect_outline(x + 7, y, WIDTH - 14, ROW - 2, GRAY);
            font.draw(screen, x + 14, y + 5, 13, GOLD, true, TIERS[i]);
            let reward = font.fit_prefix(11, false, &tier.reward, WIDTH - 87);
            font.draw(screen, x + 77, y + 6, 11, GOLD, false, reward);
            for (j, (label, done)) in tier.tasks.iter().enumerate() {
                let text = format!("{} {}", if *done { "[x]" } else { "[ ]" }, label);
                let fitted = font.fit_prefix(12, false, &text, WIDTH - 110);
                font.draw(
                    screen,
                    x + 15,
                    y + 23 + j as i32 * 17,
                    12,
                    if *done { GREEN } else { WHITE },
                    false,
                    fitted,
                );
            }
            let (status, color) = if tier.claimed {
                ("Claimed", GREEN)
            } else if !tier.complete() {
                ("Pending", GRAY)
            } else if area.tiers[..i].iter().all(|t| t.claimed) {
                ("Claim", CYAN)
            } else {
                ("Locked", GRAY)
            };
            font.draw(screen, x + WIDTH - 82, y + 29, 13, color, true, status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SessionEvent;
    use rs2009_protocol::diary::Tier;
    #[test]
    fn diary_navigation_and_claim_use_the_selected_tier() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        let regions = (0..2)
            .map(|n| Area {
                name: format!("Region {n}"),
                tiers: std::array::from_fn(|i| Tier {
                    id: n * 4 + i as u8,
                    tasks: [("First".into(), true), ("Second".into(), true)],
                    reward: "Lamp".into(),
                    claimed: false,
                }),
            })
            .collect();
        game.handle_event(SessionEvent::Diaries(regions));
        game.toggle_tab("Quests");
        let (x, y, w, _) = GameState::quest_rect(765);
        assert_eq!(
            game.journal_press(765, ((x + w - 30) as f32, (y + 10) as f32), false),
            (true, None)
        );
        let mut click = |dx, dy| {
            game.journal_press(
                765,
                (((765 - WIDTH) / 2 + dx) as f32, (TOP + dy) as f32),
                false,
            )
        };
        assert_eq!(click(WIDTH - 30, 10), (true, None));
        assert_eq!(click(WIDTH - 55, HEADER + ROW + 30), (true, None));
        assert_eq!(
            click(WIDTH - 55, HEADER + 30),
            (true, Some(Command::ClaimDiary(4)))
        );
        assert_eq!(click(20, 10), (true, None));
        assert!(!game.quests_diary.open);
    }
}
