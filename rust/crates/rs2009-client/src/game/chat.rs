//! Chat filters are local views. They never change delivery or privacy settings.
use super::{strip_colour_tags, GameState, VecDeque};
use crate::{app::hit_rect, hud_icons::channel_rect};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Channel {
    Game,
    Public,
    Private,
    Clan,
    Trade,
}

pub(crate) const FILTERS: [Option<Channel>; 6] = [
    None,
    Some(Channel::Game),
    Some(Channel::Public),
    Some(Channel::Private),
    Some(Channel::Clan),
    Some(Channel::Trade),
];

#[derive(Default)]
pub struct ChatHistory {
    entries: VecDeque<(Channel, String)>,
    pub(crate) filter: Option<Channel>,
}

impl ChatHistory {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn front(&self) -> Option<&String> {
        self.entries.front().map(|(_, text)| text)
    }
    pub fn back(&self) -> Option<&String> {
        self.entries.back().map(|(_, text)| text)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.entries.iter().map(|(_, text)| text)
    }
    pub(super) fn visible(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.entries
            .iter()
            .filter(|(kind, _)| self.filter.is_none_or(|filter| filter == *kind))
            .map(|(_, text)| text)
    }
    pub(super) fn push(&mut self, kind: Channel, line: &str) {
        if self.entries.len() >= 10 {
            self.entries.pop_front();
        }
        self.entries.push_back((kind, strip_colour_tags(line)));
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
        if let Some((kind, last)) = self.entries.back_mut() {
            if *last == strip_colour_tags(&format!("{name}: {text}")) {
                *kind = Channel::Public;
            }
        }
    }
}

impl GameState {
    pub(crate) fn chat_filter_click(&mut self, width: i32, height: i32, mouse: (f32, f32)) {
        let rect = self.chat_rect(width, height);
        for (i, filter) in FILTERS.iter().enumerate() {
            if hit_rect(channel_rect(rect, i), mouse) {
                self.chat.filter = *filter;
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
