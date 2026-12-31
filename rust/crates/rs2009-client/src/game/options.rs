//! Game Options and the emote list use the same hit boxes for drawing and input.
use super::*;
use crate::app::{draw_centered, hit_rect};
use rs2009_protocol::{options::Options, packets::TutorialInput};

const EMOTES: &[(&str, u16)] = &[
    ("Yes", 855),
    ("No", 856),
    ("Bow", 858),
    ("Angry", 859),
    ("Think", 857),
    ("Wave", 863),
    ("Shrug", 2113),
    ("Cheer", 862),
    ("Beckon", 864),
    ("Laugh", 861),
    ("Jump for joy", 2109),
    ("Yawn", 2111),
    ("Dance", 866),
    ("Jig", 2106),
    ("Spin", 2107),
    ("Headbang", 2108),
    ("Cry", 860),
    ("Blow kiss", 1374),
    ("Panic", 2105),
    ("Raspberry", 2110),
    ("Clap", 865),
    ("Salute", 2112),
    ("Goblin bow", 2127),
    ("Goblin salute", 2128),
    ("Glass box", 1131),
    ("Climb rope", 1130),
    ("Lean", 1129),
    ("Glass wall", 1128),
    ("Idea", 4276),
    ("Stomp", 4278),
    ("Flap", 4280),
    ("Slap head", 4275),
    ("Zombie walk", 3544),
    ("Zombie dance", 3543),
    ("Zombie hand", 7272),
    ("Scared", 2836),
    ("Bunny hop", 6111),
    ("Skillcape", 0),
    ("Snowman", 7531),
    ("Air guitar", 2414),
    ("Safety first", 8770),
    ("Explore", 9990),
    ("Trick", 10530),
    ("Freeze", 11044),
    ("Give thanks", 10994),
];
const PAGE: usize = 14;
fn option([x, y, w, _]: [i32; 4], i: i32) -> [i32; 4] {
    [x + 8, y + 32 + i * 23, w - 16, 21]
}
fn emote([x, y, _, _]: [i32; 4], i: usize) -> [i32; 4] {
    [
        x + 8 + (i % 2) as i32 * 92,
        y + 31 + (i / 2) as i32 * 26,
        90,
        23,
    ]
}
fn button(screen: &mut Screen, font: &mut Font, [x, y, w, h]: [i32; 4], text: &str, color: u32) {
    screen.rect_outline(x, y, w, h, GRAY);
    draw_centered(screen, font, x + w / 2, y + 4, 11, color, text);
}
fn on(flag: bool) -> &'static str {
    if flag {
        "On"
    } else {
        "Off"
    }
}
impl GameState {
    pub(crate) fn apply_options(&mut self, options: Options) {
        if self.options.hide_roofs != options.hide_roofs {
            self.objects_anchor = None;
        }
        if let Some(design) = &mut self.design {
            design.one_button = options.one_button;
        }
        self.options = options;
    }
    pub(super) fn click_options(&mut self, rect: [i32; 4], mouse: (f32, f32)) -> Option<Command> {
        let i = (0..9).find(|&i| hit_rect(option(rect, i), mouse))?;
        let [x, _, w, _] = option(rect, i);
        let mut o = self.options;
        let slider = |max: i32| {
            (((mouse.0 as i32 - x - 76) * max + (w - 80) / 2) / (w - 80)).clamp(0, max) as u8
        };
        match i {
            0 => {
                self.run_enabled = !self.run_enabled;
                return self
                    .tutorial_step
                    .filter(|_| self.run_enabled)
                    .map(|_| Command::TutorialInput(TutorialInput::Run));
            }
            1 => o.music = slider(100),
            2 => o.effects = slider(100),
            3 => o.brightness = slider(4),
            4 => o.fixed = !o.fixed,
            5 => o.hide_roofs = !o.hide_roofs,
            6 => {
                return Some(Command::Chat(format!(
                    "::split {}",
                    if self.social.view.split { "off" } else { "on" }
                )))
            }
            7 => o.one_button = !o.one_button,
            8 => return Some(Command::Logout),
            _ => return None,
        }
        self.apply_options(o);
        Some(Command::Options(o))
    }
    pub(super) fn draw_options(&self, rect: [i32; 4], screen: &mut Screen, font: &mut Font) {
        let o = self.options;
        draw_centered(
            screen,
            font,
            rect[0] + rect[2] / 2,
            rect[1] + 9,
            14,
            GOLD,
            "Game Options",
        );
        for (i, label) in [
            format!("Run: {}", on(self.run_enabled)),
            "Music".into(),
            "Effects".into(),
            "Brightness".into(),
            if o.fixed {
                "Window: Fixed"
            } else {
                "Window: Resizable"
            }
            .into(),
            format!("Hide roofs: {}", on(o.hide_roofs)),
            format!("Split chat: {}", on(self.social.view.split)),
            if o.one_button {
                "Mouse: One button"
            } else {
                "Mouse: Two buttons"
            }
            .into(),
            "Log out (F10)".into(),
        ]
        .iter()
        .enumerate()
        {
            let r @ [x, y, w, h] = option(rect, i as i32);
            if (1..=3).contains(&i) {
                let value = [o.music, o.effects, 25 * o.brightness][i - 1];
                screen.fill_rect(x + 76, y + 2, w - 80, h - 4, pack(49, 39, 32));
                screen.fill_rect(
                    x + 76,
                    y + 2,
                    (w - 80) * i32::from(value) / 100,
                    h - 4,
                    pack(137, 74, 22),
                );
                screen.rect_outline(x + 75, y + 1, w - 78, h - 2, GRAY);
                font.draw(screen, x + 2, y + 4, 11, WHITE, false, label);
                draw_centered(
                    screen,
                    font,
                    x + 76 + (w - 80) / 2,
                    y + 4,
                    11,
                    WHITE,
                    &format!("{value}%"),
                );
            } else {
                button(screen, font, r, label, WHITE)
            }
        }
    }
    fn emote_sequence(&self, index: usize) -> Option<u16> {
        let &(label, id) = EMOTES.get(index)?;
        if index < 22 {
            return Some(id);
        }
        if label == "Skillcape" {
            return self
                .equipment
                .iter()
                .find_map(|item| rs2009_protocol::capes::worn(item.item_id))
                .map(|cape| cape.sequence);
        }
        None
    }
    pub(super) fn click_emotes(&mut self, rect: [i32; 4], mouse: (f32, f32)) -> Option<Command> {
        let i = (0..PAGE + 2).find(|&i| hit_rect(emote(rect, i), mouse))?;
        if i == PAGE {
            self.emote_page = self.emote_page.saturating_sub(1);
            return None;
        }
        if i == PAGE + 1 {
            self.emote_page = (self.emote_page + 1).min(EMOTES.len().div_ceil(PAGE) - 1);
            return None;
        }
        let index = self.emote_page * PAGE + i;
        let &(label, _) = EMOTES.get(index)?;
        let Some(sequence) = self.emote_sequence(index) else {
            self.push_chat(&format!("{label} is locked."));
            return None;
        };
        self.player_anim.play_action(sequence);
        if label == "Skillcape" {
            self.cape_emote = self
                .equipment
                .iter()
                .find_map(|item| capes::Emote::new(item.item_id));
        }
        Some(if self.tutorial_step.is_some() {
            Command::TutorialInput(TutorialInput::Emote)
        } else {
            Command::Emote(sequence)
        })
    }
    pub(super) fn draw_emotes(&self, rect: [i32; 4], screen: &mut Screen, font: &mut Font) {
        draw_centered(
            screen,
            font,
            rect[0] + rect[2] / 2,
            rect[1] + 9,
            14,
            GOLD,
            &format!(
                "Emotes  {}/{}",
                self.emote_page + 1,
                EMOTES.len().div_ceil(PAGE)
            ),
        );
        for (i, &(name, _)) in EMOTES
            .iter()
            .skip(self.emote_page * PAGE)
            .take(PAGE)
            .enumerate()
        {
            let unlocked = self.emote_sequence(self.emote_page * PAGE + i).is_some();
            button(
                screen,
                font,
                emote(rect, i),
                name,
                if unlocked { WHITE } else { GRAY },
            );
        }
        button(screen, font, emote(rect, PAGE), "Previous", GOLD);
        button(screen, font, emote(rect, PAGE + 1), "Next", GOLD);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::tutorial::tab;
    #[test]
    fn capes_click_the_actual_skillcape_button_for_each_variant() {
        let mut g = GameState::new(None, "test".into(), "user".into());
        g.extra_tab = Some(tab::EMOTES);
        let i = EMOTES.iter().position(|e| e.0 == "Skillcape").unwrap();
        g.emote_page = i / PAGE;
        let rect = GameState::extra_tab_rect(765, 503);
        let [x, y, _, _] = emote(rect, i % PAGE);
        let mouse = ((x + 4) as f32, (y + 4) as f32);
        for cape in rs2009_protocol::capes::CAPES {
            for id in cape.base..=cape.hood() {
                g.equipment = vec![InvItemView {
                    slot: 0,
                    item_id: id,
                    amount: 1,
                    name: item_name(id).into(),
                }];
                let action = g.click_emotes(rect, mouse);
                if id == cape.hood() {
                    assert_eq!(action, None);
                } else {
                    assert_eq!(action, Some(Command::Emote(cape.sequence)));
                    assert_eq!(g.player_anim.seq_id, Some(cape.sequence));
                    assert!(g.cape_emote.is_some());
                }
            }
        }
    }

    #[test]
    fn capes_context_menu_keeps_normal_talk_and_buys_one_bundle() {
        let mut g = GameState::new(None, "test".into(), "user".into());
        g.npcs.insert(
            4,
            NpcView {
                index: 4,
                npc_id: 8275,
                x: 3222,
                y: 3218,
                plane: 0,
                hp_pct: 0,
                talkable: 1,
            },
        );
        let (x, y) = g.camera.world_to_screen(640.0, 480.0, 3222, 3218);
        g.build_menu(640.0, 480.0, x, y);
        let menu = g.menu.as_ref().unwrap();
        assert_eq!(menu.entries[0].action, MenuAction::Talk(4));
        assert_eq!(menu.entries[1].action, MenuAction::CapeShop(4));
        assert_eq!(
            g.menu_pick(640, 480, x, y + 30.0 + ContextMenu::ROW as f32),
            Some(Command::CapeShop(4))
        );
        g.shop = Some((
            4,
            vec![ShopEntryView {
                item_id: 9786,
                amount: 1,
                price: 99000,
                name: "Slayer cape".into(),
            }],
        ));
        let (x, y, w, _) = GameState::bank_rect(765);
        assert_eq!(
            g.click_shop(765., (x + w - 10) as f32, (y + 30) as f32),
            Some(Command::ShopAction {
                npc_index: 4,
                item: 9786,
                amount: 1,
                buy: true
            })
        );
    }
    #[test]
    fn settings_hit_boxes_control_volume_brightness_and_display() {
        let mut g = GameState::new(None, "test".into(), "user".into());
        g.extra_tab = Some(tab::OPTIONS);
        for (index, expected) in [(1, 0), (2, 100), (3, 4), (4, 1), (5, 0), (7, 1)] {
            let [x, y, w, _] = option(g.side_panel_rect(765, 503), index);
            let mouse = (
                (x + if expected == 0 { 76 } else { w - 2 }) as f32,
                (y + 5) as f32,
            );
            let (true, Some(Command::Options(o))) = g.click_extra_tab(765, 503, mouse) else {
                panic!("missing option")
            };
            assert_eq!(o, g.options);
            assert_eq!(
                match index {
                    1 => o.music,
                    2 => o.effects,
                    3 => o.brightness,
                    4 => o.fixed as u8,
                    5 => o.hide_roofs as u8,
                    _ => o.one_button as u8,
                },
                expected
            );
        }
    }
    #[test]
    fn emote_click_plays_wave_and_locked_emotes_do_not_replace_it() {
        let mut g = GameState::new(None, "test".into(), "user".into());
        g.extra_tab = Some(tab::EMOTES);
        g.tutorial_step = Some(24);
        let click = |g: &mut GameState, i| {
            let [x, y, _, _] = emote(GameState::extra_tab_rect(765, 503), i);
            g.click_extra_tab(765, 503, ((x + 6) as f32, (y + 6) as f32))
                .1
        };
        assert_eq!(
            click(&mut g, 5),
            Some(Command::TutorialInput(TutorialInput::Emote))
        );
        assert_eq!(g.player_anim.seq_id, Some(863));
        g.tutorial_step = None;
        assert_eq!(click(&mut g, 5), Some(Command::Emote(863)));
        click(&mut g, PAGE + 1);
        assert_eq!(click(&mut g, 8), None);
        assert_eq!(g.player_anim.seq_id, Some(863));
    }
}
