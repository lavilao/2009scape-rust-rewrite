//! Side controls for interface 762. Dragging uses absolute server slots, even
//! after selecting a tab or scrolling to the bottom of a long list.
use super::*;
use crate::app::{draw_centered, hit_rect};
use rs2009_protocol::bank::{Control, Status};
use winit::keyboard::KeyCode;
const ROWS: usize = 12;
#[derive(Clone, Copy)]
enum Input {
    NewPin,
    Confirm,
    Unlock,
    Tab(u8),
}
#[derive(Default)]
pub(crate) struct Panel {
    pub status: Status,
    offset: usize,
    input: Option<Input>,
    value: String,
    confirm: String,
    drag: Option<u8>,
}
impl Panel {
    fn edit(&mut self, input: Input) {
        self.input = Some(input);
        self.value.clear();
    }
    fn reset(&mut self) {
        self.input = None;
        self.value.clear();
        self.confirm.clear();
        self.drag = None;
    }
    pub fn editing(&self) -> bool {
        self.input.is_some()
    }
    fn visible(&self, item: &InvItemView) -> bool {
        self.status.selected == 0
            || self.status.assigned.get(item.slot as usize) == Some(&self.status.selected)
    }
}
fn button(x: i32, y: i32, i: i32) -> [i32; 4] {
    [x - 154 + (i % 2) * 75, y + 5 + i / 2 * 24, 73, 22]
}
fn tab_at(x: i32, y: i32, mouse: (f32, f32)) -> Option<u8> {
    (0..10)
        .find(|&n| hit_rect(button(x, y, n), mouse))
        .map(|n| n as u8)
}
impl GameState {
    pub(super) fn bank_status(&mut self, status: Status) {
        let b = &mut self.bank_ui;
        if b.status.selected != status.selected {
            b.offset = 0;
        }
        if status.locked || status.deposit_only {
            self.bank.clear();
        }
        b.reset();
        if status.locked {
            b.edit(Input::Unlock);
        }
        b.status = status;
    }
    pub(crate) fn bank_key(&mut self, key: KeyCode, text: Option<&str>) -> Option<Command> {
        let b = &mut self.bank_ui;
        let edit = b.input?;
        match key {
            KeyCode::Escape => {
                if b.status.locked {
                    self.bank_open = false;
                }
                b.reset();
            }
            KeyCode::Backspace => {
                b.value.pop();
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if !matches!(edit, Input::Tab(_)) && b.value.len() != 4 {
                    return None;
                }
                let value = std::mem::take(&mut b.value);
                let action = match edit {
                    Input::Tab(n) => Control::Rename(n, value),
                    Input::Unlock => Control::Unlock(value),
                    Input::NewPin => {
                        b.confirm = value;
                        b.edit(Input::Confirm);
                        return None;
                    }
                    Input::Confirm if value == b.confirm => Control::SetPin(value),
                    Input::Confirm => {
                        b.reset();
                        self.push_chat("The PINs did not match.");
                        return None;
                    }
                };
                b.reset();
                return Some(Command::BankControl(action));
            }
            _ => {
                for ch in text.unwrap_or_default().chars() {
                    if matches!(edit, Input::Tab(_)) {
                        if b.value.len() < 12 && (ch.is_ascii_alphanumeric() || ch == ' ') {
                            b.value.push(ch);
                        }
                    } else if b.value.len() < 4 && ch.is_ascii_digit() {
                        b.value.push(ch);
                    }
                }
            }
        }
        None
    }
    fn bank_offset(&self) -> usize {
        self.bank_ui.offset.min(
            self.bank
                .iter()
                .filter(|row| self.bank_ui.visible(row))
                .count()
                .saturating_sub(ROWS),
        )
    }
    pub(crate) fn bank_scroll(&mut self, width: i32, mouse: (f32, f32), up: bool) -> bool {
        let (x, y, w, h) = Self::bank_rect(width);
        if !self.bank_open || !hit_rect([x, y, w, h], mouse) {
            return false;
        }
        let offset = self.bank_offset();
        self.bank_ui.offset = if up {
            offset.saturating_sub(3)
        } else {
            offset + 3
        };
        true
    }
    fn bank_row(&self, width: i32, mouse: (f32, f32)) -> Option<&InvItemView> {
        let (x, y, w, _) = Self::bank_rect(width);
        if !hit_rect([x, y + 26, w, 22 * ROWS as i32], mouse) {
            return None;
        }
        let index = self.bank_offset() + (mouse.1 as i32 - y - 26) as usize / 22;
        self.bank
            .iter()
            .filter(|row| self.bank_ui.visible(row))
            .nth(index)
    }
    pub(super) fn click_bank(&self, width: f32, sx: f32, sy: f32, right: bool) -> Option<Command> {
        let row = self.bank_row(width as i32, (sx, sy))?;
        if row.amount == 0 {
            return Some(Command::BankControl(Control::Release(row.slot)));
        }
        Some(Command::BankAction {
            slot: row.slot,
            action: if right {
                bank_action::WITHDRAW_ALL
            } else {
                bank_action::WITHDRAW_ONE
            },
        })
    }
    pub(crate) fn bank_release(&mut self, width: i32, mouse: (f32, f32)) -> Option<Command> {
        let from = self.bank_ui.drag.take()?;
        if !self.bank_open {
            return None;
        }
        let (x, y, _, _) = Self::bank_rect(width);
        if let Some(tab) = tab_at(x, y, mouse) {
            return Some(Command::BankControl(Control::Assign(from, tab)));
        }
        let to = self.bank_row(width, mouse)?.slot;
        if from == to {
            self.click_bank(width as f32, mouse.0, mouse.1, false)
        } else {
            Some(Command::BankControl(Control::Move(from, to)))
        }
    }
    pub(crate) fn bank_press(
        &mut self,
        width: i32,
        mouse: (f32, f32),
        right: bool,
    ) -> (bool, Option<Command>) {
        let (x, y, w, h) = Self::bank_rect(width);
        if !self.bank_open
            || self.dialogue.is_some()
            || self.trade.is_some()
            || self.shop.is_some()
            || !hit_rect([x - 158, y, w + 158, h], mouse)
        {
            return (false, None);
        }
        let hit = |i| hit_rect(button(x, y, i), mouse);
        if self.bank_ui.status.locked {
            if hit(16) {
                return (true, Some(Command::BankControl(Control::DeletePin)));
            }
            self.bank_ui.edit(Input::Unlock);
            return (true, None);
        }
        if self.bank_ui.editing() {
            return (true, None);
        }
        if self.bank_ui.status.deposit_only {
            return (
                true,
                hit(14).then_some(Command::BankControl(Control::DepositPack)),
            );
        }
        if let Some(tab) = tab_at(x, y, mouse) {
            if tab > 0 && (right || self.bank_ui.status.tabs[tab as usize - 1].is_empty()) {
                self.bank_ui.edit(Input::Tab(tab));
                return (true, None);
            }
            return (true, Some(Command::BankControl(Control::Select(tab))));
        }
        let control = if hit(10) {
            Some(Control::Insert)
        } else if hit(11) {
            Some(Control::Notes)
        } else if hit(12) {
            Some(Control::Placeholders)
        } else if hit(13) {
            self.bank_ui.offset = 0;
            None
        } else if hit(14) {
            Some(Control::DepositPack)
        } else if hit(15) {
            Some(Control::DepositBox)
        } else if hit(16) {
            if self.bank_ui.status.protected {
                Some(if self.bank_ui.status.deletion_days.is_some() {
                    Control::KeepPin
                } else {
                    Control::DeletePin
                })
            } else {
                self.bank_ui.edit(Input::NewPin);
                None
            }
        } else if hit(17) {
            self.bank_open = false;
            None
        } else if hit(18) {
            self.bank_ui.offset = self.bank_offset().saturating_sub(ROWS);
            None
        } else if hit(19) {
            self.bank_ui.offset = self.bank_offset() + ROWS;
            None
        } else if right {
            return (true, self.click_bank(width as f32, mouse.0, mouse.1, true));
        } else {
            self.bank_ui.drag = self.bank_row(width, mouse).map(|r| r.slot);
            None
        };
        (true, control.map(Command::BankControl))
    }
    pub(super) fn draw_bank(&mut self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::bank_rect(screen.width as i32);
        crate::app::draw_stone_panel(screen, [x - 158, y, w + 158, h]);
        if self.ifaces.group(762).is_some() {
            self.draw_real_frame(screen, font, 762, x - 158, y);
        }
        screen.blend_rect(x - 156, y + 2, w + 154, h - 4, BLACK, 198);
        let b = &self.bank_ui;
        let s = &b.status;
        let mut draw = |i, label: &str, color| {
            let [bx, by, bw, bh] = button(x, y, i);
            screen.rect_outline(bx, by, bw, bh, GRAY);
            let text = font.fit_prefix(11, false, label, bw - 4);
            draw_centered(screen, font, bx + bw / 2, by + 4, 11, color, text);
        };
        if !s.locked && !s.deposit_only {
            draw(0, "All", if s.selected == 0 { GOLD } else { WHITE });
            for (i, title) in s.tabs.iter().enumerate() {
                draw(
                    i as i32 + 1,
                    if title.is_empty() { "+ Tab" } else { title },
                    if s.selected as usize == i + 1 {
                        GOLD
                    } else {
                        WHITE
                    },
                );
            }
            draw(10, if s.insert { "Insert" } else { "Swap" }, GOLD);
            draw(11, if s.noted { "Notes" } else { "Items" }, GOLD);
            draw(
                12,
                if s.placeholders {
                    "Keep: On"
                } else {
                    "Keep: Off"
                },
                WHITE,
            );
            draw(13, "Top", WHITE);
            draw(15, "Box", WHITE);
            draw(17, "Close", WHITE);
            draw(18, "Page up", WHITE);
            draw(19, "Page down", WHITE);
        }
        if !s.locked {
            draw(14, "Store pack", GOLD);
        }
        if !s.deposit_only {
            draw(
                16,
                if !s.protected {
                    "Set PIN"
                } else if s.locked || s.deletion_days.is_none() {
                    "Delete PIN"
                } else {
                    "Keep PIN"
                },
                WHITE,
            );
        }
        let title = if s.locked {
            "Bank PIN"
        } else if s.deposit_only {
            "Deposit box"
        } else {
            "Bank"
        };
        draw_centered(screen, font, x + w / 2, y + 6, 14, GOLD, title);
        if let Some(input) = b.input {
            let prompt = match input {
                Input::Tab(_) => "Tab name (empty removes)",
                Input::NewPin => "Choose four digits",
                Input::Confirm => "Repeat PIN",
                Input::Unlock => "Enter your PIN",
            };
            draw_centered(screen, font, x + w / 2, y + 92, 13, WHITE, prompt);
            let text = if matches!(input, Input::Tab(_)) {
                b.value.clone()
            } else {
                "*".repeat(b.value.len())
            };
            draw_centered(
                screen,
                font,
                x + w / 2,
                y + 122,
                15,
                GOLD,
                &format!("{text}_"),
            );
            draw_centered(
                screen,
                font,
                x + w / 2,
                y + 156,
                12,
                WHITE,
                "Enter to confirm, Esc to cancel",
            );
        } else if !s.locked && !s.deposit_only {
            let offset = self.bank_offset();
            let mut rows = self.bank.iter().filter(|item| b.visible(item)).skip(offset);
            for (index, item) in rows.by_ref().take(ROWS).enumerate() {
                let ry = y + 26 + index as i32 * 22;
                self.item_icons.draw(
                    screen,
                    font,
                    item.item_id,
                    item.amount,
                    &item.name,
                    [x + 8, ry - 3, 24, 22],
                    false,
                );
                let text = format!("{} x{}", item.name, item.amount);
                let label = font.fit_prefix(13, false, &text, w - 43);
                font.draw(
                    screen,
                    x + 36,
                    ry,
                    13,
                    if item.amount == 0 { GRAY } else { WHITE },
                    false,
                    label,
                );
            }
            let count = self.bank.iter().filter(|i| b.visible(i)).count();
            font.draw(
                screen,
                x + 10,
                y + 301,
                12,
                GOLD,
                false,
                &format!(
                    "{}-{} of {count}",
                    (offset + 1).min(count),
                    (offset + ROWS).min(count)
                ),
            );
            font.draw(
                screen,
                x - 152,
                y + 252,
                11,
                WHITE,
                false,
                "Drag to move or file in tab",
            );
            font.draw(
                screen,
                x - 152,
                y + 269,
                11,
                WHITE,
                false,
                "Right-click tab to edit",
            );
            font.draw(
                screen,
                x - 152,
                y + 286,
                11,
                WHITE,
                false,
                "Click zero to release",
            );
        } else if s.deposit_only {
            draw_centered(
                screen,
                font,
                x + w / 2,
                y + 100,
                12,
                WHITE,
                "Choose items in your pack.",
            );
        }
        if let Some(days) = s.deletion_days {
            font.draw(
                screen,
                x - 152,
                y + 306,
                11,
                GOLD,
                false,
                &format!("PIN deletion in {days} days"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bank_scroll_filter_drag_and_pin_input() {
        let mut g = GameState::new(None, "Test".into(), "user".into());
        g.bank_open = true;
        let mut status = Status {
            selected: 2,
            assigned: (0..50).map(|i| if i % 2 == 0 { 2 } else { 1 }).collect(),
            ..Default::default()
        };
        status.tabs[1] = "Logs".into();
        g.bank_status(status);
        g.bank = (0..50)
            .map(|i| InvItemView {
                slot: i,
                item_id: 1000 + u16::from(i),
                amount: 1,
                name: "Item".into(),
            })
            .collect();
        let (x, y, _, _) = GameState::bank_rect(640);
        let row = ((x + 45) as f32, (y + 34) as f32);
        assert!(g.bank_scroll(640, row, false));
        assert_eq!(g.bank_row(640, row).unwrap().slot, 6);
        assert_eq!(g.bank_press(640, row, false), (true, None));
        assert_eq!(
            g.bank_release(640, (row.0, row.1 + 22.)),
            Some(Command::BankControl(Control::Move(6, 8)))
        );
        g.bank_press(640, row, false);
        let [bx, by, _, _] = button(x, y, 2);
        assert_eq!(
            g.bank_release(640, ((bx + 2) as f32, (by + 2) as f32)),
            Some(Command::BankControl(Control::Assign(6, 2)))
        );
        g.bank_status(Status {
            protected: true,
            locked: true,
            ..Default::default()
        });
        assert!(g.bank.is_empty());
        g.bank_key(KeyCode::Digit0, Some("01a23"));
        assert_eq!(
            g.bank_key(KeyCode::Enter, None),
            Some(Command::BankControl(Control::Unlock("0123".into())))
        );
        assert!(g.chat_input.is_empty());
    }
}
