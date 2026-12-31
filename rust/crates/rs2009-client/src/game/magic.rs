//! The server chooses the active spellbook. The client only tracks page and item selection.
use super::{item_name, Command, Font, GameState, Screen, GOLD, GRAY, WHITE};
use crate::app::{draw_centered, hit_rect};
use rs2009_protocol::{
    magic::{Spell, BOOKS, SPELLS},
    packets::skill_id,
};

const ROWS: usize = 7;
#[derive(Default)]
pub(super) struct Panel {
    book: usize,
    page: usize,
    pub(super) target: Option<&'static str>,
}
impl Panel {
    pub(super) fn new(book: u8) -> Self {
        let book = usize::from(book);
        Self {
            book: if book < BOOKS.len() { book } else { 0 },
            ..Default::default()
        }
    }
    fn spells(&self) -> impl Iterator<Item = &'static Spell> {
        let book = self.book;
        SPELLS.iter().filter(move |s| usize::from(s.book) == book)
    }
    fn pages(&self) -> usize {
        self.spells().count().div_ceil(ROWS)
    }
    fn rows(&self, [x, y, w, _]: [i32; 4]) -> impl Iterator<Item = (&'static Spell, [i32; 4])> {
        self.spells()
            .skip(self.page * ROWS)
            .take(ROWS)
            .enumerate()
            .map(move |(i, s)| (s, [x + 9, y + 30 + i as i32 * 21, w - 18, 20]))
    }
}
fn buttons([x, y, w, _]: [i32; 4]) -> [[i32; 4]; 3] {
    [
        [x + 9, y + 216, 35, 22],
        [x + 48, y + 216, w - 96, 22],
        [x + w - 44, y + 216, 35, 22],
    ]
}
impl GameState {
    pub(super) fn click_magic(&mut self, rect: [i32; 4], mouse: (f32, f32)) -> Option<Command> {
        let [prev, off, next] = buttons(rect);
        if hit_rect(prev, mouse) {
            self.magic.page = self.magic.page.saturating_sub(1);
        } else if hit_rect(next, mouse) {
            self.magic.page = (self.magic.page + 1).min(self.magic.pages() - 1);
        } else if hit_rect(off, mouse) {
            return Some(Command::Chat("::spell off".into()));
        } else {
            let (spell, _) = self.magic.rows(rect).find(|(_, r)| hit_rect(*r, mouse))?;
            if !spell.targets_item() {
                return Some(Command::Chat(format!("::spell {}", spell.name)));
            }
            self.extra_tab = None;
            self.inv_open = true;
            self.using_item = None;
            self.magic.target = Some(spell.name);
            self.push_chat(&format!(
                "Select an inventory item for {}. Right-click to cancel.",
                spell.name
            ));
        }
        None
    }
    pub(super) fn draw_magic(&self, rect: [i32; 4], screen: &mut Screen, font: &mut Font) {
        let [x, y, w, _] = rect;
        let title = format!(
            "{} Magic   {}/{}",
            BOOKS[self.magic.book],
            self.magic.page + 1,
            self.magic.pages()
        );
        draw_centered(screen, font, x + w / 2, y + 9, 14, GOLD, &title);
        let mut hover = None;
        for (s, r @ [left, top, width, height]) in self.magic.rows(rect) {
            if hit_rect(r, self.mouse) {
                screen.fill_rect(left, top, width, height, crate::render::pack(112, 58, 31));
                hover = Some(s);
            }
            let color = if self.skills[skill_id::MAGIC].level >= s.level {
                WHITE
            } else {
                GRAY
            };
            font.draw(
                screen,
                left + 6,
                top + 2,
                13,
                GOLD,
                false,
                &s.level.to_string(),
            );
            font.draw(screen, left + 32, top + 2, 13, color, false, s.name);
        }
        if let Some(spell) = hover {
            for (row, pair) in spell.runes.chunks(2).enumerate() {
                let costs = pair
                    .iter()
                    .map(|&(id, n)| format!("{n} {}", item_name(id).trim_end_matches(" rune")))
                    .collect::<Vec<_>>()
                    .join("   ");
                draw_centered(
                    screen,
                    font,
                    x + w / 2,
                    y + 180 + 16 * row as i32,
                    12,
                    GOLD,
                    &costs,
                );
            }
        } else {
            draw_centered(
                screen,
                font,
                x + w / 2,
                y + 186,
                12,
                WHITE,
                "Hover to see rune costs",
            );
        }
        for ([x, y, w, h], label) in buttons(rect).into_iter().zip(["<", "Autocast off", ">"]) {
            screen.rect_outline(x, y, w, h, GRAY);
            draw_centered(screen, font, x + w / 2, y + 2, 13, WHITE, label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{InvItemView, PackLayout, SessionEvent};
    use rs2009_protocol::magic::{ANCIENT, LUNAR};

    #[test]
    fn magic_panel_paginates_and_uses_server_book_and_inventory_slot() {
        let mut g = GameState::new(None, "Test".into(), "wizard".into());
        let rect = GameState::extra_tab_rect(765, 503);
        let point = |[x, y, _, _]: [i32; 4]| ((x + 5) as f32, (y + 5) as f32);
        g.toggle_tab("Magic");
        let first = point(g.magic.rows(rect).next().unwrap().1);
        assert_eq!(
            g.click_extra_tab(765, 503, first),
            (true, Some(Command::Chat("::spell Wind Strike".into())))
        );
        let next = point(buttons(rect)[2]);
        for _ in 0..3 {
            g.click_extra_tab(765, 503, next);
        }
        let p = point(
            g.magic
                .rows(rect)
                .find(|(s, _)| s.name == "High Alchemy")
                .unwrap()
                .1,
        );
        g.mouse = p;
        g.draw_extra_tab(&mut Screen::new(765, 503), &mut Font::embedded());
        assert_eq!(g.click_extra_tab(765, 503, p), (true, None));
        assert!(g.inv_open && g.extra_tab.is_none());
        g.inventory.push(InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        });
        let pack = PackLayout::new(765, 503);
        assert_eq!(
            g.click_panel(
                765.,
                503.,
                (pack.cells_x() + 2) as f32,
                (pack.inventory_y() + 2) as f32,
                false
            ),
            Some(Command::Chat("::spell High Alchemy 1:1277".into()))
        );
        assert_eq!(g.magic.target, None);
        g.toggle_tab("Magic");
        for (book, spell) in [(ANCIENT, "Smoke Rush"), (LUNAR, "Bake Pie")] {
            g.handle_event(SessionEvent::Spellbook(book));
            assert_eq!(g.magic.page, 0);
            assert_eq!(g.magic.rows(rect).next().unwrap().0.name, spell);
        }
    }
}
