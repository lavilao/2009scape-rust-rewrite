//! The contact tabs and split chat overlay. The same row layout drives drawing and clicks.
use super::*;
use crate::app::{draw_centered, hit_rect};
use rs2009_protocol::social::{SocialEvent, SocialView, MODES, RANKS};
use rs2009_protocol::tutorial::tab;

#[derive(Default)]
pub(super) struct Panel {
    pub view: SocialView,
    pub page: usize,
    pub setup: bool,
    whispers: VecDeque<(String, f32)>,
}

#[derive(Clone)]
enum Action {
    Send(String),
    Prompt(String),
    Page(usize),
    Setup,
    None,
}
struct Button {
    rect: [i32; 4],
    text: String,
    action: Action,
    color: u32,
}
fn rank(n: u8) -> &'static str {
    RANKS.get(n as usize).copied().unwrap_or("Guest")
}
fn mode(n: u8) -> &'static str {
    MODES.get(n as usize).copied().unwrap_or("Off")
}
fn next_rank(n: u8) -> &'static str {
    RANKS[(n as usize + 1) % RANKS.len()]
}

impl GameState {
    pub(super) fn social_event(&mut self, event: SocialEvent) {
        match event {
            SocialEvent::Update(view) => {
                if view.clan.as_ref().map(|c| &c.owner)
                    != self.social.view.clan.as_ref().map(|c| &c.owner)
                {
                    self.social.setup = false;
                    self.social.page = 0;
                }
                if !view.split {
                    self.social.whispers.clear();
                }
                self.social.view = view;
            }
            SocialEvent::Private { .. } if self.social.view.split => {
                let whispers = &mut self.social.whispers;
                if whispers.len() == 5 {
                    whispers.pop_front();
                }
                whispers.push_back((strip_colour_tags(&event.line().unwrap()), 10_000.0));
            }
            SocialEvent::Private { .. } => self
                .chat
                .push(chat::Channel::Private, &event.line().unwrap()),
            SocialEvent::Clan { .. } => self.chat.push(chat::Channel::Clan, &event.line().unwrap()),
        }
    }
    pub(super) fn draw_whispers(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        [x, y, w, _]: [i32; 4],
    ) {
        let mut row = y - 17;
        for (line, remaining) in self.social.whispers.iter_mut().rev() {
            *remaining -= self.frame_delta_ms.max(0.0);
            let mut rest = line.as_str();
            let mut lines = vec![];
            while !rest.is_empty() {
                let part = font.fit_prefix(13, false, rest, w - 10);
                if part.is_empty() {
                    break;
                }
                lines.push(part);
                rest = &rest[part.len()..];
            }
            for part in lines.into_iter().rev() {
                if row >= y - 5 * 15 - 2 {
                    font.draw(screen, x + 6, row + 1, 13, BLACK, false, part);
                    font.draw(screen, x + 5, row, 13, CYAN, false, part);
                }
                row -= 15;
            }
        }
        self.social.whispers.retain(|(_, ms)| *ms > 0.0);
    }
    fn social_buttons(&self, tab: u8, [x, y, _, _]: [i32; 4]) -> Vec<Button> {
        use Action::*;
        let view = &self.social.view;
        let mut buttons = Vec::new();
        let mut add = |left, top, width, text: String, action, color| {
            buttons.push(Button {
                rect: [x + left, y + top, width, 18],
                text,
                action,
                color,
            })
        };
        let mut rows = Vec::new();
        let mut title = String::new();
        match tab {
            tab::FRIENDS => {
                title = "Friends List".into();
                add(
                    8,
                    181,
                    88,
                    "Add friend".into(),
                    Prompt("::friend ".into()),
                    GOLD,
                );
                add(100, 181, 90, "Send PM".into(), Prompt("::pm ".into()), GOLD);
                add(
                    8,
                    202,
                    99,
                    format!("Private: {}", mode(view.privacy)),
                    Send(format!("::private {}", mode((view.privacy % 3 + 1) % 3))),
                    WHITE,
                );
                add(
                    109,
                    202,
                    81,
                    format!("Split: {}", if view.split { "On" } else { "Off" }),
                    Send(format!("::split {}", if view.split { "off" } else { "on" })),
                    WHITE,
                );
                for (name, world) in &view.friends {
                    rows.push((
                        name.clone(),
                        world.map_or("Offline".into(), |w| format!("World {w}")),
                        Prompt(format!("::pm {name}:")),
                        Send(format!("::unfriend {name}")),
                        if world.is_some() { GREEN } else { GRAY },
                    ));
                }
            }
            tab::IGNORE => {
                title = "Ignore List".into();
                add(
                    8,
                    181,
                    182,
                    "Add ignore".into(),
                    Prompt("::ignore ".into()),
                    GOLD,
                );
                for name in &view.ignored {
                    rows.push((
                        name.clone(),
                        "Blocked".into(),
                        None,
                        Send(format!("::unignore {name}")),
                        GRAY,
                    ));
                }
            }
            tab::CLAN => {
                if let Some(c) = &view.clan {
                    let owner = c.owner.eq_ignore_ascii_case(&self.username);
                    title = format!("{} ({})", c.title, c.owner);
                    if owner && self.social.setup {
                        title = "Clan setup".into();
                        for (name, r) in &c.ranks {
                            rows.push((
                                name.clone(),
                                rank(*r).into(),
                                Send(format!("::rank {} {name}", rank((*r % 7) + 1))),
                                Send(format!("::rank Guest {name}")),
                                GOLD,
                            ));
                        }
                        add(
                            8,
                            181,
                            90,
                            format!("Talk: {}", rank(c.talk)),
                            Send(format!("::talkrank {}", next_rank(c.talk))),
                            WHITE,
                        );
                        add(
                            100,
                            181,
                            90,
                            format!("Kick: {}", rank(c.kick)),
                            Send(format!("::kickrank {}", next_rank(c.kick))),
                            WHITE,
                        );
                        add(
                            8,
                            202,
                            60,
                            "Recruit".into(),
                            Prompt("::rank Recruit ".into()),
                            GOLD,
                        );
                        add(
                            70,
                            202,
                            59,
                            "Rename".into(),
                            Prompt("::create ".into()),
                            GOLD,
                        );
                        add(131, 202, 59, "Back".into(), Setup, WHITE);
                    } else {
                        for (name, r) in &c.members {
                            let edit = if owner && !name.eq_ignore_ascii_case(&self.username) {
                                Send(format!("::rank {} {name}", rank((*r % 7) + 1)))
                            } else {
                                None
                            };
                            let kick = if !name.eq_ignore_ascii_case(&self.username) {
                                Send(format!("::kick {name}"))
                            } else {
                                None
                            };
                            rows.push((name.clone(), rank(*r).into(), edit, kick, GOLD));
                        }
                        add(8, 181, 88, "Message".into(), Prompt("/".into()), GOLD);
                        add(100, 181, 90, "Leave".into(), Send("::leave".into()), WHITE);
                        if owner {
                            add(8, 202, 182, "Clan setup".into(), Setup, GOLD);
                        }
                    }
                } else {
                    title = "Clan Chat".into();
                    add(
                        8,
                        181,
                        182,
                        "Join by owner's name".into(),
                        Prompt("::join ".into()),
                        GOLD,
                    );
                    add(
                        8,
                        202,
                        182,
                        "Create or rename clan".into(),
                        Prompt("::create ".into()),
                        WHITE,
                    );
                }
            }
            _ => {}
        }
        add(8, 9, 182, title, None, GOLD);
        let pages = rows.len().div_ceil(8).max(1);
        let page = self.social.page.min(pages - 1);
        for (i, (name, status, edit, remove, color)) in
            rows.into_iter().skip(page * 8).take(8).enumerate()
        {
            let top = 31 + i as i32 * 18;
            add(8, top, 93, name, edit.clone(), WHITE);
            add(101, top, 65, status, edit, color);
            if !matches!(remove, None) {
                add(168, top, 22, "x".into(), remove, RED);
            }
        }
        if page > 0 {
            add(8, 223, 42, "Prev".into(), Page(page - 1), WHITE);
        }
        add(51, 223, 96, format!("{} / {}", page + 1, pages), None, GRAY);
        if page + 1 < pages {
            add(148, 223, 42, "Next".into(), Page(page + 1), WHITE);
        }
        buttons
    }
    pub(super) fn click_social(
        &mut self,
        tab: u8,
        rect: [i32; 4],
        mouse: (f32, f32),
    ) -> Option<Command> {
        let button = self
            .social_buttons(tab, rect)
            .into_iter()
            .find(|b| hit_rect(b.rect, mouse))?;
        match button.action {
            Action::Send(command) => return Some(Command::Chat(command)),
            Action::Prompt(prefix) => {
                self.chat_open = true;
                self.chat_input = prefix;
            }
            Action::Page(page) => self.social.page = page,
            Action::Setup => {
                self.social.setup = !self.social.setup;
                self.social.page = 0;
            }
            Action::None => {}
        }
        None
    }
    pub(super) fn draw_social(
        &mut self,
        tab: u8,
        rect @ [x, y, w, h]: [i32; 4],
        screen: &mut Screen,
        font: &mut Font,
    ) {
        let group = match tab {
            tab::FRIENDS => 550,
            tab::IGNORE => 551,
            _ => 589,
        };
        if self.ifaces.group(group).is_some() {
            // Constrain the widget tree to its sidebar parent and replace scripted labels.
            let mut panel = Screen::new(w as usize, h as usize);
            let mut ctx = crate::ifaces::WidgetDraw {
                store: &self.ifaces,
                group,
                overrides: &|_, _| Some(String::new()),
                colors: &|_, _| None,
                sprites: Some(&mut self.sprites),
            };
            crate::ifaces::draw_interface(&mut panel, font, &mut ctx, (0, 0));
            for (i, px) in panel.buf.into_iter().enumerate().filter(|(_, px)| *px != 0) {
                screen.px(x + i as i32 % w, y + i as i32 / w, px);
            }
        }
        screen.blend_rect(x + 7, y + 7, w - 14, h - 14, BLACK, 154);
        for button in self.social_buttons(tab, rect) {
            let [bx, by, bw, bh] = button.rect;
            if !matches!(button.action, Action::None) && by >= y + 180 {
                screen.rect_outline(bx, by, bw, bh, GRAY);
            }
            let label = font.fit_prefix(12, false, &button.text, bw - 3);
            draw_centered(screen, font, bx + bw / 2, by + 2, 12, button.color, label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn social_tabs_route_clicks_and_split_whispers_expire() {
        let mut game = GameState::new(None, "Test".into(), "Bob".into());
        game.toggle_tab("Friends");
        let [x, y, _, _] = GameState::extra_tab_rect(765, 503);
        let click = |game: &mut GameState, dx, dy| {
            game.click_extra_tab(765, 503, ((x + dx) as f32, (y + dy) as f32))
                .1
        };
        click(&mut game, 20, 190);
        assert_eq!(game.chat_input, "::friend ");
        game.social_event(SocialEvent::Update(SocialView {
            friends: vec![("Alice".into(), Some(1))],
            split: true,
            ..Default::default()
        }));
        click(&mut game, 25, 37);
        game.type_char('a');
        assert_eq!(
            game.submit_chat(),
            Some(Command::Chat("::pm Alice:a".into()))
        );
        assert_eq!(
            click(&mut game, 174, 37),
            Some(Command::Chat("::unfriend Alice".into()))
        );
        let pm = SocialEvent::Private {
            outgoing: false,
            peer: "Alice".into(),
            text: "hello".into(),
        };
        game.handle_event(SessionEvent::Social(pm.clone()));
        assert!(game.chat.is_empty());
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        game.draw_interface(&mut screen, &mut font);
        let top = hud_icons::chatbox_rect(765, 503, GameState::TAB_STRIP_H)[1] as usize;
        assert!(screen
            .buf
            .chunks(765)
            .take(top)
            .skip(top - 18)
            .any(|row| row[..160].contains(&CYAN)));
        game.frame_delta_ms = 11000.0;
        game.draw_interface(&mut screen, &mut font);
        assert!(game.social.whispers.is_empty());
        game.social_event(SocialEvent::Update(SocialView::default()));
        game.social_event(pm);
        assert_eq!(game.chat.back().unwrap(), "From Alice: hello");
        game.toggle_tab("Clan");
        click(&mut game, 35, 188);
        assert_eq!(game.chat_input, "::join ");
    }
}
