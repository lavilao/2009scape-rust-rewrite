//! 2009Scape native client (rev 530 family) — a real OS window, no Java.
//!
//! Modules:
//! * [`render`] — software framebuffer + fontdue text (headless-testable)
//! * [`world`] — camera projection + terrain from the real 530 cache
//! * [`game`] — playing state (player, NPCs, chat) + the world/HUD renderer
//! * [`session`] — TCP play session on a background thread (login → frames)
//! * [`app`] — winit window glue (login screen, input, frame loop)
//! * [`smoke`] — the headless protocol flows used by the e2e tests
//!
//! Cipher note: the client's outgoing opcodes use the plain-seed stream
//! (`IsaacCipher::decode_cipher`) while incoming opcodes use the +50 stream
//! (`IsaacCipher::encode_cipher`) — the mirrors of the server's pair.

mod action_sequence;
mod actor_heading;
pub mod app;
pub mod audio;
mod bitmap_font;
pub mod camera3;
pub mod game;
mod hud_icons;
pub mod ifaces;
mod item_icons;
pub mod itemdata;
pub mod mesh;
#[cfg(test)]
mod mixed_sessions;
pub mod models;
pub mod music_tracks;
pub mod render;
pub mod render_gpu;
mod rt4;
pub mod session;
mod setup;
pub mod skills;
pub mod smoke;
pub mod sprites;
mod title;
pub mod world;

pub use app::{App, ClientState, LoginState};
pub use game::{Command, GameState, SessionEvent};
pub use render::Screen;
pub use session::SessionHandle;
pub use smoke::{
    block_matches, handshake_frame_is_js5, name_hash_of, run_js5_flow, run_login_flow,
    run_worldlist_flow, ClientError, LoginSummary, SmokeSummary,
};

use rs2009_protocol::packets::NpcView;

/// Wire view of one NPC (re-exported for tests and tooling).
pub type NpcWire = NpcView;
