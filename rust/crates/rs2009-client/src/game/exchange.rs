//! Native exchange window. Search and offer drafts stay local until confirmation.
use super::*;
use crate::app::{draw_centered, hit_rect};
use rs2009_protocol::exchange::{catalogue, Exchange, Offer, SLOTS};
use winit::keyboard::KeyCode;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    Quantity,
    Price,
}
struct Draft {
    slot: u8,
    buy: bool,
    query: String,
    item: Option<u16>,
    quantity: String,
    price: String,
    field: Field,
    page: usize,
}
#[derive(Default)]
pub(crate) struct Panel {
    pub open: bool,
    offers: Vec<Offer>,
    draft: Option<Draft>,
    selected: Option<i64>,
}
#[derive(Clone, Copy)]
enum Action {
    Close,
    Back,
    New(u8, bool),
    Inspect(i64),
    Collect(i64),
    Cancel(i64),
    Select(u16),
    Focus(Field),
    Price(i32),
    Confirm,
    Page(usize),
}
struct Button([i32; 4], String, Action);
fn origin(w: i32, h: i32) -> (i32, i32) {
    (
        (w - 512) / 2,
        ((h - 334 - GameState::TAB_STRIP_H) / 2).min(h - 337).max(0),
    )
}
fn item_label(id: u16) -> &'static str {
    catalogue().get(&id).map_or("Item", |p| p.name.as_str())
}
impl Panel {
    pub fn key(&mut self, key: KeyCode, text: Option<&str>) {
        if key == KeyCode::Escape {
            self.open = false;
            return;
        }
        let Some(d) = &mut self.draft else { return };
        let value = match d.field {
            Field::Search => &mut d.query,
            Field::Quantity => &mut d.quantity,
            Field::Price => &mut d.price,
        };
        if key == KeyCode::Backspace {
            value.pop();
        } else {
            for ch in text.unwrap_or_default().chars() {
                if (d.field == Field::Search
                    && value.len() < 25
                    && (ch.is_ascii_graphic() || ch == ' '))
                    || (d.field != Field::Search && value.len() < 10 && ch.is_ascii_digit())
                {
                    value.push(ch);
                }
            }
        }
        if d.field == Field::Search {
            d.page = 0;
        }
    }
    fn buttons(&self, inv: &[InvItemView]) -> Vec<Button> {
        use Action::*;
        let mut out = vec![Button([476, 7, 26, 22], "X".into(), Close)];
        if let Some(d) = &self.draft {
            out.push(Button(
                [16, 40, 230, 23],
                format!(
                    "Search: {}{}",
                    d.query,
                    if d.field == Field::Search { "_" } else { "" }
                ),
                Focus(Field::Search),
            ));
            let q = d.query.to_ascii_lowercase();
            let mut results = catalogue()
                .iter()
                .filter(|(id, p)| {
                    (d.buy || inv.iter().any(|i| i.item_id == **id))
                        && (p.name.to_ascii_lowercase().contains(&q) || id.to_string() == q)
                })
                .skip(d.page * 9);
            for (j, (id, p)) in results.by_ref().take(9).enumerate() {
                out.push(Button(
                    [16, 69 + 23 * j as i32, 230, 21],
                    format!("{}   {} gp", p.name, p.price),
                    Select(*id),
                ));
            }
            if d.page > 0 {
                out.push(Button(
                    [16, 278, 105, 20],
                    "Previous".into(),
                    Page(d.page - 1),
                ));
            }
            if results.next().is_some() {
                out.push(Button([138, 278, 108, 20], "Next".into(), Page(d.page + 1)));
            }
            if d.item.is_some() {
                for (y, label, value, field) in [
                    (93, "Quantity", &d.quantity, Field::Quantity),
                    (124, "Price each", &d.price, Field::Price),
                ] {
                    out.push(Button(
                        [263, y, 231, 25],
                        format!(
                            "{label}: {value}{}",
                            if field == d.field { "_" } else { "" }
                        ),
                        Focus(field),
                    ));
                }
                for (j, pct) in [-5, -1, 0, 1, 5].into_iter().enumerate() {
                    out.push(Button(
                        [263 + 47 * j as i32, 157, 44, 24],
                        if pct == 0 {
                            "Guide".into()
                        } else {
                            format!("{pct:+}%")
                        },
                        Price(pct),
                    ));
                }
                out.push(Button([263, 237, 231, 30], "Confirm offer".into(), Confirm));
            }
        } else if let Some(id) = self.selected {
            if let Some(o) = self.offers.iter().find(|o| o.id == id) {
                if o.items > 0 || o.coins > 0 {
                    out.push(Button([55, 225, 190, 31], "Collect".into(), Collect(id)));
                }
                if !o.cancelled && o.filled < o.quantity {
                    out.push(Button(
                        [267, 225, 190, 31],
                        "Cancel offer".into(),
                        Cancel(id),
                    ));
                }
            }
        } else {
            for slot in 0..SLOTS {
                let (x, y) = (
                    14 + i32::from(slot % 3) * 163,
                    40 + i32::from(slot / 3) * 133,
                );
                if let Some(o) = self.offers.iter().find(|o| o.slot == slot) {
                    out.push(Button(
                        [x + 6, y + 85, 144, 25],
                        "View / collect".into(),
                        Inspect(o.id),
                    ));
                } else {
                    for (dx, buy) in [(6, true), (81, false)] {
                        out.push(Button(
                            [x + dx, y + 65, 69, 30],
                            if buy { "Buy" } else { "Sell" }.into(),
                            New(slot, buy),
                        ));
                    }
                }
            }
            return out;
        }
        out.push(Button([16, 303, 110, 22], "Back".into(), Back));
        out
    }
}
impl GameState {
    pub(super) fn exchange_event(&mut self, event: Exchange) {
        let panel = &mut self.exchange;
        if event.open {
            panel.open = true;
            panel.draft = None;
            panel.selected = None;
            self.menu = None;
            self.chat_open = false;
        }
        panel.offers = event.offers;
    }
    pub(crate) fn exchange_click(&mut self, w: i32, h: i32, mouse: (f32, f32)) -> Option<Command> {
        use Action::*;
        let (x, y) = origin(w, h);
        let panel = &mut self.exchange;
        let Button(_, _, action) = panel
            .buttons(&self.inventory)
            .into_iter()
            .find(|b| hit_rect(b.0, (mouse.0 - x as f32, mouse.1 - y as f32)))?;
        match action {
            Close => panel.open = false,
            Back => {
                panel.draft = None;
                panel.selected = None;
            }
            New(slot, buy) => {
                panel.draft = Some(Draft {
                    slot,
                    buy,
                    query: String::new(),
                    item: None,
                    quantity: "1".into(),
                    price: String::new(),
                    field: Field::Search,
                    page: 0,
                })
            }
            Inspect(id) => panel.selected = Some(id),
            Cancel(id) => return Some(Command::Chat(format!("::ge cancel {id}"))),
            Collect(id) => return Some(Command::Chat(format!("::ge collect {id}"))),
            _ => {
                let d = panel.draft.as_mut()?;
                match action {
                    Select(id) => {
                        d.item = Some(id);
                        d.price = catalogue()[&id].price.to_string();
                        d.quantity = "1".into();
                    }
                    Page(page) => d.page = page,
                    Focus(field) => {
                        d.field = field;
                        match field {
                            Field::Quantity => d.quantity.clear(),
                            Field::Price => d.price.clear(),
                            _ => {}
                        }
                    }
                    Price(pct) => {
                        let guide = catalogue()[&d.item?].price;
                        let base = d.price.parse::<i64>().unwrap_or(guide.into());
                        let delta = (base * i64::from(pct.unsigned_abs()) / 100).max(1);
                        d.price = if pct == 0 {
                            guide.to_string()
                        } else {
                            (base + delta * i64::from(pct.signum()))
                                .clamp(1, i32::MAX as i64)
                                .to_string()
                        };
                    }
                    Confirm => {
                        let qty = d.quantity.parse::<u32>().ok()?;
                        let price = d.price.parse::<u32>().ok()?;
                        if !qty
                            .checked_mul(price)
                            .is_some_and(|n| n > 0 && n <= i32::MAX as u32)
                        {
                            return None;
                        }
                        let side = if d.buy { "buy" } else { "sell" };
                        let command = format!("::ge {side} {} {} {qty} {price}", d.slot, d.item?);
                        panel.draft = None;
                        return Some(Command::Chat(command));
                    }
                    _ => unreachable!(),
                }
            }
        }
        None
    }
    pub(super) fn draw_exchange(&mut self, screen: &mut Screen, font: &mut Font) {
        if !self.exchange.open {
            return;
        }
        let (x, y) = origin(screen.width as i32, screen.height as i32);
        crate::app::draw_stone_panel(screen, [x, y, 512, 334]);
        if self.ifaces.group(105).is_some() {
            self.draw_real_frame(screen, font, 105, x, y);
        }
        screen.blend_rect(x + 7, y + 6, 498, 322, BLACK, 210);
        let panel = &self.exchange;
        let mut label = |screen: &mut Screen, dx, dy, width, color, text: &str| {
            let text = font.fit_prefix(13, false, text, width);
            draw_centered(screen, font, x + dx, y + dy, 13, color, text);
        };
        label(screen, 256, 11, 400, GOLD, "Grand Exchange");
        if let Some(d) = &panel.draft {
            label(
                screen,
                379,
                42,
                225,
                GOLD,
                if d.buy { "Buy offer" } else { "Sell offer" },
            );
            if let Some(id) = d.item {
                label(screen, 379, 66, 226, WHITE, item_label(id));
                let total = d
                    .quantity
                    .parse::<u32>()
                    .ok()
                    .and_then(|q| q.checked_mul(d.price.parse().ok()?))
                    .filter(|&n| n > 0 && n <= i32::MAX as u32);
                label(
                    screen,
                    379,
                    198,
                    227,
                    GOLD,
                    &total.map_or("Check quantity and price".into(), |n| {
                        format!("Total: {n} gp")
                    }),
                );
            } else {
                label(screen, 379, 100, 220, WHITE, "Choose an item on the left");
            }
        } else if let Some(id) = panel.selected {
            if let Some(o) = panel.offers.iter().find(|o| o.id == id) {
                label(screen, 256, 65, 450, GOLD, item_label(o.item));
                label(
                    screen,
                    256,
                    101,
                    450,
                    WHITE,
                    &format!(
                        "{} of {} filled at a limit of {} gp",
                        o.filled, o.quantity, o.price
                    ),
                );
                label(
                    screen,
                    256,
                    150,
                    450,
                    CYAN,
                    &format!("Available: {} items and {} gp", o.items, o.coins),
                );
            }
        } else {
            for slot in 0..SLOTS {
                let (dx, dy) = (
                    14 + i32::from(slot % 3) * 163,
                    40 + i32::from(slot / 3) * 133,
                );
                screen.rect_outline(x + dx, y + dy, 156, 120, GRAY);
                if let Some(o) = panel.offers.iter().find(|o| o.slot == slot) {
                    label(screen, dx + 78, dy + 7, 145, GOLD, item_label(o.item));
                    let side = if o.cancelled {
                        "Cancelled"
                    } else if o.buy {
                        "Buy"
                    } else {
                        "Sell"
                    };
                    label(
                        screen,
                        dx + 78,
                        dy + 29,
                        145,
                        WHITE,
                        &format!("{side}  {} / {}", o.filled, o.quantity),
                    );
                    screen.fill_rect(x + dx + 10, y + dy + 55, 136, 7, GRAY);
                    screen.fill_rect(
                        x + dx + 10,
                        y + dy + 55,
                        (136 * u64::from(o.filled) / u64::from(o.quantity.max(1))) as i32,
                        7,
                        if o.cancelled { RED } else { GREEN },
                    );
                } else {
                    label(screen, dx + 78, dy + 26, 145, GRAY, "Empty slot");
                }
            }
        }
        for Button([dx, dy, w, h], text, _) in panel.buttons(&self.inventory) {
            screen.blend_rect(x + dx, y + dy, w, h, pack(89, 70, 46), 210);
            screen.rect_outline(x + dx, y + dy, w, h, pack(158, 132, 84));
            label(screen, dx + w / 2, dy + (h - 15) / 2, w - 6, WHITE, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange_setup_and_collection_use_drawn_buttons() {
        let mut game = GameState::new(None, "Test".into(), "buyer".into());
        game.exchange_event(Exchange {
            open: true,
            offers: vec![],
        });
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        game.draw_exchange(&mut screen, &mut font);
        let (x, y) = origin(640, 480);
        let click = |g: &mut GameState, dx, dy| {
            g.exchange_click(640, 480, ((x + dx) as f32, (y + dy) as f32))
        };
        click(&mut game, 45, 115);
        game.exchange.key(KeyCode::KeyL, Some("1511"));
        click(&mut game, 50, 78);
        click(&mut game, 300, 104);
        game.exchange.key(KeyCode::Digit2, Some("2"));
        click(&mut game, 462, 163);
        assert_eq!(
            click(&mut game, 366, 251),
            Some(Command::Chat("::ge buy 0 1511 2 126".into()))
        );
        game.exchange_event(Exchange {
            open: true,
            offers: vec![Offer {
                slot: 0,
                id: 42,
                buy: true,
                item: 1511,
                quantity: 2,
                price: 126,
                filled: 2,
                cancelled: false,
                items: 2,
                coins: 12,
            }],
        });
        click(&mut game, 86, 135);
        assert_eq!(
            click(&mut game, 123, 240),
            Some(Command::Chat("::ge collect 42".into()))
        );
        game.exchange.key(KeyCode::Escape, None);
        assert!(!game.exchange.open);
    }
}
