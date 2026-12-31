//! Native social events. Keep channel identity separate from player-supplied text.
use serde::{Deserialize, Serialize};

pub const OPCODE_SOCIAL: u8 = 112;
pub const RANKS: [&str; 9] = [
    "Guest",
    "Friend",
    "Recruit",
    "Corporal",
    "Sergeant",
    "Lieutenant",
    "Captain",
    "General",
    "Owner",
];
pub const OWNER: u8 = 8;
pub const MODES: [&str; 3] = ["On", "Friends", "Off"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClanView {
    pub owner: String,
    pub title: String,
    pub talk: u8,
    pub kick: u8,
    pub members: Vec<(String, u8)>,
    /// Owner-only roster, including offline ranks.
    pub ranks: Vec<(String, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialView {
    pub friends: Vec<(String, Option<u16>)>,
    pub ignored: Vec<String>,
    pub privacy: u8,
    pub split: bool,
    pub clan: Option<ClanView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialEvent {
    Update(SocialView),
    Private {
        outgoing: bool,
        peer: String,
        text: String,
    },
    Clan {
        title: String,
        sender: String,
        text: String,
    },
}

impl SocialEvent {
    pub fn frame(&self) -> Vec<u8> {
        let mut bytes = vec![OPCODE_SOCIAL];
        serde_json::to_writer(&mut bytes, self).expect("infallible social event serialization");
        bytes
    }

    pub fn decode(payload: &[u8]) -> Option<Self> {
        serde_json::from_slice(payload).ok()
    }

    pub fn line(&self) -> Option<String> {
        match self {
            Self::Update(_) => None,
            Self::Private {
                outgoing,
                peer,
                text,
            } => {
                let direction = if *outgoing { "To" } else { "From" };
                Some(format!("{direction} {peer}: {text}"))
            }
            Self::Clan {
                title,
                sender,
                text,
            } => Some(format!("[{title}] {sender}: {text}")),
        }
    }
}
