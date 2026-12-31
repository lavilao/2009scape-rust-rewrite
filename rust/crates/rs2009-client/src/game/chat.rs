//! Chat filters are local views. They never change delivery or privacy settings.
use super::{strip_colour_tags, GameState, VecDeque};
use crate::{app::hit_rect, hud_icons::channel_rect};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Channel {
    Game,
    Public,
    Private,
    Clan,
    Trade,
    Assist,
}

pub(crate) const FILTERS: [Option<Channel>; 7] = [
    None,
    Some(Channel::Game),
    Some(Channel::Public),
    Some(Channel::Private),
    Some(Channel::Clan),
    Some(Channel::Trade),
    Some(Channel::Assist),
];

/// Original filter display values. Unsupported transports have no mode value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ChatMode {
    On,
    Friends,
    Off,
    Hide,
}

impl ChatMode {
    pub(crate) fn from_value(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::On,
            1 => Self::Friends,
            2 => Self::Off,
            3 => Self::Hide,
            _ => return None,
        })
    }

    pub(crate) fn label(self) -> (&'static str, u32) {
        match self {
            Self::On => ("On", 0xff00ff00),
            Self::Friends => ("Friends", 0xffffff00),
            Self::Off => ("Off", 0xffff0000),
            Self::Hide => ("Hide", 0xff00ffff),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Unread {
    remaining: u16,
    blue: bool,
    active: bool,
    source: u64,
}

#[derive(Default)]
pub struct ChatHistory {
    entries: VecDeque<(u64, Channel, String)>,
    pub(crate) filter: Option<Channel>,
    unread: [Unread; 7],
    hovered: Option<usize>,
    // History and overhead speech arrive separately. Defer alert classification
    // until the event batch is complete so public speech never flashes Game.
    pending_alerts: Vec<(u64, Channel)>,
    next_message_id: u64,
    cycle_remainder: Duration,
}

impl ChatHistory {
    fn repaint_alerts(&mut self) {
        for unread in &mut self.unread {
            unread.blue = unread.remaining / 25 % 2 == 1;
        }
    }

    pub(crate) fn hover(&mut self, hovered: Option<usize>) {
        if self.hovered != hovered {
            self.hovered = hovered;
            self.repaint_alerts();
        }
    }

    pub(crate) fn select(&mut self, filter: Option<Channel>) {
        self.filter = filter;
        self.repaint_alerts();
        if let Some(index) = FILTERS.iter().position(|value| *value == filter) {
            if index == 0 {
                self.unread.fill(Unread::default());
                self.pending_alerts.clear();
            } else {
                self.unread[index] = Unread::default();
                self.pending_alerts
                    .retain(|(_, channel)| Some(*channel) != filter);
            }
        }
    }

    /// Scripts 180 and 182 start at 249, repaint every 25 client cycles and
    /// stop on 25. The final blue graphic remains until selection clears it.
    pub(crate) fn advance(&mut self, elapsed: Duration) {
        for (source, channel) in self.pending_alerts.drain(..) {
            if self.filter.is_none() || self.filter == Some(channel) {
                continue;
            }
            let index = FILTERS
                .iter()
                .position(|value| *value == Some(channel))
                .unwrap();
            if self.unread[index].remaining <= 24 {
                self.unread[index] = Unread {
                    remaining: 249,
                    blue: false,
                    active: true,
                    source,
                };
            }
        }
        let total = self.cycle_remainder.saturating_add(elapsed);
        let cycles = total.as_nanos() / 20_000_000;
        self.cycle_remainder = Duration::from_nanos((total.as_nanos() % 20_000_000) as u64);
        // Every possible alert reaches its final frame within 225 cycles.
        for _ in 0..cycles.min(225) {
            for index in 1..self.unread.len() {
                if !self.unread[index].active {
                    continue;
                }
                let unread = &mut self.unread[index];
                if unread.remaining % 25 == 0 {
                    unread.blue = unread.remaining / 25 % 2 == 1;
                }
                if unread.remaining <= 25 {
                    unread.active = false;
                } else {
                    unread.remaining -= 1;
                }
            }
        }
    }

    pub(crate) fn button_sprite(&self, index: usize, hovered: bool) -> u16 {
        if index == 7 {
            return if hovered { 1025 } else { 1024 };
        }
        let selected = FILTERS.get(index) == Some(&self.filter);
        match (selected, hovered) {
            (true, true) => 1023,
            (false, true) => 1020,
            (true, false) => 1022,
            _ if self.unread.get(index).is_some_and(|unread| unread.blue) => 1021,
            _ => 1019,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn front(&self) -> Option<&String> {
        self.entries.front().map(|(_, _, text)| text)
    }
    pub fn back(&self) -> Option<&String> {
        self.entries.back().map(|(_, _, text)| text)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.entries.iter().map(|(_, _, text)| text)
    }
    pub(super) fn visible(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.entries
            .iter()
            .filter(|(_, kind, _)| self.filter.is_none_or(|filter| filter == *kind))
            .map(|(_, _, text)| text)
    }
    pub(super) fn push(&mut self, kind: Channel, line: &str) {
        if self.entries.len() >= 10 {
            self.entries.pop_front();
        }
        self.next_message_id = self.next_message_id.wrapping_add(1);
        let id = self.next_message_id;
        self.entries.push_back((id, kind, strip_colour_tags(line)));
        self.pending_alerts.push((id, kind));
    }
    pub(super) fn message(&mut self, line: &str) {
        // Native trade notices use the general message opcode. Public speech
        // is paired separately below, so player text cannot imitate a notice.
        let trade = line.starts_with("Trade request sent to ")
            || line.starts_with("Accepted trade with ")
            || line.ends_with(" wishes to trade with you.")
            || line.ends_with(" declined your trade request.")
            || matches!(
                line,
                "Open the trade request to accept or decline." | "Trade cancelled."
            );
        self.push(if trade { Channel::Trade } else { Channel::Game }, line);
    }
    pub(super) fn speech(&mut self, name: &str, text: &str) {
        // Both transports deliver history first and overhead speech second.
        // Match the exact pair, since system messages can also contain ': '.
        if let Some((id, kind, last)) = self.entries.back_mut() {
            if *kind != Channel::Public && *last == strip_colour_tags(&format!("{name}: {text}")) {
                let previous = *kind;
                *kind = Channel::Public;
                // The second packet can arrive on a later frame. Clear only
                // an alert created by this entry, preserving real Game alerts.
                if let Some(index) = FILTERS.iter().position(|filter| *filter == Some(previous)) {
                    if self.unread[index].source == *id {
                        self.unread[index] = Unread::default();
                    }
                }
                if let Some((_, pending)) = self
                    .pending_alerts
                    .iter_mut()
                    .find(|(source, _)| source == id)
                {
                    *pending = Channel::Public;
                } else {
                    self.pending_alerts.push((*id, Channel::Public));
                }
            }
        }
    }
}

impl GameState {
    pub(crate) fn chat_filter_click(&mut self, width: i32, height: i32, mouse: (f32, f32)) {
        let rect = self.chat_rect(width, height);
        for (i, filter) in FILTERS.iter().enumerate() {
            if hit_rect(channel_rect(rect, i), mouse) {
                self.chat.select(*filter);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SessionEvent;
    use rs2009_protocol::social::SocialEvent;

    #[test]
    fn unread_timer_matches_script_182_and_keeps_its_final_blue_frame() {
        let mut chat = ChatHistory::default();
        chat.select(Some(Channel::Game));
        chat.push(Channel::Public, "Hello");
        chat.advance(Duration::ZERO);
        assert_eq!(chat.unread[2].remaining, 249);
        assert_eq!(chat.button_sprite(2, false), 1019);
        for cycle in 1..=250 {
            chat.advance(Duration::from_millis(20));
            let remaining = 249u16.saturating_sub(cycle).max(25);
            assert_eq!(chat.unread[2].remaining, remaining);
            let expected_blue = if cycle < 25 {
                false
            } else {
                ((cycle - 25) / 25).min(8) % 2 == 0
            };
            assert_eq!(chat.unread[2].blue, expected_blue, "cycle {cycle}");
        }
        assert!(!chat.unread[2].active);
        assert_eq!(chat.button_sprite(2, false), 1021);
        chat.push(Channel::Public, "Another message");
        chat.advance(Duration::from_secs(60));
        assert_eq!(chat.unread[2].remaining, 25, "active unread never restarts");
        chat.select(Some(Channel::Public));
        assert_eq!(chat.unread[2].remaining, 0);
        assert_eq!(chat.button_sprite(2, false), 1022);
        assert_eq!(chat.button_sprite(2, true), 1023);
    }

    #[test]
    fn unread_uses_client_cycles_and_clears_selected_or_all_channels() {
        let mut chat = ChatHistory::default();
        chat.select(Some(Channel::Game));
        chat.push(Channel::Private, "Private");
        chat.push(Channel::Clan, "Clan");
        chat.advance(Duration::from_millis(19));
        assert_eq!(chat.unread[3].remaining, 249);
        chat.advance(Duration::from_millis(1));
        assert_eq!(chat.unread[3].remaining, 248);
        chat.advance(Duration::from_millis(480));
        assert_eq!(chat.button_sprite(3, false), 1021);
        assert_eq!(
            chat.button_sprite(3, true),
            1020,
            "hover takes precedence over unread"
        );
        chat.select(Some(Channel::Private));
        assert_eq!(chat.unread[3].remaining, 0);
        assert!(chat.unread[4].remaining > 0);
        chat.select(None);
        assert!(chat.unread.iter().all(|unread| unread.remaining == 0));
        for channel in FILTERS.into_iter().flatten() {
            chat.push(channel, "Visible in All");
        }
        chat.advance(Duration::from_secs(1));
        assert!(chat.unread.iter().all(|unread| unread.remaining == 0));
    }

    #[test]
    fn hover_repaints_current_phase_and_report_has_its_own_large_graphic() {
        let mut chat = ChatHistory::default();
        chat.select(Some(Channel::Private));
        chat.push(Channel::Public, "Hello");
        chat.advance(Duration::ZERO);
        assert_eq!(chat.button_sprite(2, false), 1019);
        chat.hover(Some(1));
        assert_eq!(chat.button_sprite(2, false), 1021);
        assert_eq!(chat.button_sprite(7, false), 1024);
        assert_eq!(chat.button_sprite(7, true), 1025);
    }

    #[test]
    fn speech_classification_alerts_public_without_alerting_game() {
        let mut chat = ChatHistory::default();
        chat.select(Some(Channel::Private));
        chat.message("Pat: Hello");
        chat.speech("Pat", "Hello");
        chat.advance(Duration::from_millis(500));
        assert_eq!(chat.unread[1].remaining, 0);
        assert_eq!(chat.unread[2].remaining, 224);
        assert_eq!(chat.button_sprite(2, false), 1021);
        chat.message("Quest points: 5");
        chat.speech("Quest points", "A different message");
        chat.advance(Duration::ZERO);
        assert_eq!(chat.unread[1].remaining, 249);
    }

    #[test]
    fn speech_on_a_later_frame_clears_only_its_own_game_alert() {
        for earlier_game_message in [false, true] {
            let mut chat = ChatHistory::default();
            chat.select(Some(Channel::Private));
            if earlier_game_message {
                chat.message("Quest points: 5");
                chat.advance(Duration::from_millis(20));
            }
            chat.message("Pat: Hello");
            chat.advance(Duration::from_millis(500));
            assert!(chat.unread[1].remaining > 0);
            chat.speech("Pat", "Hello");
            chat.advance(Duration::ZERO);
            assert_eq!(chat.unread[1].remaining > 0, earlier_game_message);
            assert_eq!(chat.unread[2].remaining, 249);
        }
    }

    #[test]
    fn original_mode_labels_preserve_colors_and_reject_unknown_values() {
        for (value, text, color) in [
            (0, "On", 0xff00ff00),
            (1, "Friends", 0xffffff00),
            (2, "Off", 0xffff0000),
            (3, "Hide", 0xff00ffff),
        ] {
            assert_eq!(ChatMode::from_value(value).unwrap().label(), (text, color));
        }
        assert_eq!(ChatMode::from_value(4), None);
    }

    #[test]
    #[ignore = "requires the user's revision-530 cache in RS2009_CACHE"]
    fn real_footer_matches_reference_sprite_and_glyph_framebuffers() {
        use crate::{
            hud_icons,
            render::{Font, Screen},
            sprites::SpriteCache,
        };
        let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let mut sprites = SpriteCache::new(Some(std::path::Path::new(&dir)));
        let mut font = Font::embedded();
        let mut checksum = 0xcbf29ce484222325u64;
        // Independent cache decoder and interface-751 paragraph renderer.
        // Cover all seven selections, small/large hovers, three private modes,
        // persistent unread graphics, and both authored and narrow widths.
        for width in [519, 428] {
            for selected in 0..7 {
                for hovered in [None, Some(selected), Some(7)] {
                    for private in 0..3 {
                        let mut chat = ChatHistory::default();
                        chat.select(FILTERS[selected]);
                        if selected != 0 {
                            chat.push(FILTERS[selected % 6 + 1].unwrap(), "Unread");
                            chat.advance(Duration::from_millis(4500));
                        }
                        let rect = [0, 0, width, 165];
                        let mouse = hovered.map_or((-1., -1.), |index| {
                            let [x, y, w, h] = channel_rect(rect, index);
                            ((x + w / 2) as f32, (y + h / 2) as f32)
                        });
                        let mut screen = Screen::new(width as usize, 165);
                        hud_icons::draw_chatbox(
                            &mut sprites,
                            &mut screen,
                            &mut font,
                            rect,
                            &mut chat,
                            mouse,
                            private,
                        );
                        for &pixel in &screen.buf[142 * width as usize..] {
                            for byte in pixel.to_be_bytes() {
                                checksum = (checksum ^ u64::from(byte)).wrapping_mul(0x100000001b3);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(checksum, 0xedb4807482be993d);
    }

    #[test]
    fn filters_match_both_frames_and_do_not_destroy_history() {
        let mut game = GameState::new(None, "Offline".into(), "Pat".into());
        for event in [
            SessionEvent::Message("Quest points: 5".into()),
            SessionEvent::Message("Pat: Hi".into()),
            SessionEvent::Speech(String::new(), "Hi".into()),
            SessionEvent::Social(SocialEvent::Private {
                outgoing: false,
                peer: "Sam".into(),
                text: "Bye".into(),
            }),
            SessionEvent::Social(SocialEvent::Clan {
                title: "Crew".into(),
                sender: "Pat".into(),
                text: "Yes".into(),
            }),
            SessionEvent::Message("Sam wishes to trade with you.".into()),
        ] {
            game.handle_event(event);
        }
        for (w, h, fixed) in [(765, 503, true), (640, 480, false), (1024, 768, false)] {
            game.options.fixed = fixed;
            let rect = game.chat_rect(w, h);
            for i in [1, 2, 3, 4, 5, 0] {
                let [x, y, bw, bh] = channel_rect(rect, i);
                game.chat_filter_click(w, h, ((x + bw / 2) as f32, (y + bh / 2) as f32));
                if i == 0 {
                    assert_eq!(game.chat.visible().count(), 5);
                } else {
                    assert_eq!(game.chat.visible().count(), 1);
                    assert_eq!(game.chat.visible().next(), game.chat.iter().nth(i - 1));
                }
            }
            game.chat_filter_click(w, h, (10., rect[1] as f32 + 20.));
            assert_eq!(game.chat.filter, None);
        }
    }
}
