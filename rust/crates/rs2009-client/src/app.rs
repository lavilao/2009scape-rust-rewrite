//! The winit application: window, login screen, input routing and the
//! frame loop that renders [`crate::game::GameState`].
//!
//! Window/GUI glue lives here; everything testable lives in the other
//! modules so the crate stays testable headless.

use crate::game::{Command, GameState, SessionEvent};
use crate::render::{pack, Font, Screen, BLACK, DARK, GOLD, GRAY, WHITE};
use crate::render_gpu::GpuRenderer;
use crate::session::SessionHandle;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorIcon, Window, WindowId};

/// Which screen the client shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientState {
    Login,
    Connecting,
    Playing,
}

/// Backend selection for the client window (ADR 001: wgpu GPU with
/// `softbuffer` software fallback; CI/headless runs always use software).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RendererChoice {
    #[default]
    Auto,
    Gpu,
    Software,
}

impl std::str::FromStr for RendererChoice {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "gpu" => Ok(Self::Gpu),
            "sw" | "software" => Ok(Self::Software),
            _ => Err(format!("unknown renderer '{s}' (auto|gpu|sw)")),
        }
    }
}

/// Login form state (username/password/status), UI-testable.
#[derive(Debug, Clone, Default)]
pub struct LoginState {
    pub username: String,
    pub password: String,
    pub focus_password: bool,
    pub form_open: bool,
    new_user: bool,
    pub status: String,
}

impl LoginState {
    pub fn type_char(&mut self, ch: char) {
        let field = if self.focus_password {
            &mut self.password
        } else {
            &mut self.username
        };
        if field.len() < 24 {
            field.push(ch);
        }
    }

    pub fn backspace(&mut self) {
        let field = if self.focus_password {
            &mut self.password
        } else {
            &mut self.username
        };
        field.pop();
    }

    pub fn toggle_field(&mut self) {
        self.focus_password = !self.focus_password;
    }

    /// The password shown as asterisks.
    pub fn masked_password(&self) -> String {
        "*".repeat(self.password.len())
    }

    pub fn ready(&self) -> bool {
        !self.username.trim().is_empty() && !self.password.is_empty()
    }
}

/// Frame pacing target (60 fps).
const FRAME: Duration = Duration::from_micros(16_667);
// The title is not animated; keep polling the network/input but do not
// paint a full window 60 times a second while the player is logging in.
const TITLE_FRAME: Duration = Duration::from_millis(100);

pub struct App {
    pub state: ClientState,
    pub login: LoginState,
    pub game: Option<GameState>,
    pub session: Option<SessionHandle>,
    pub screen: Screen,
    pub font: Font,
    pub mouse: (f32, f32),
    keys_held: HashSet<KeyCode>,
    last_frame: Instant,
    next_frame: Instant,
    frame_count: u32,
    fps_timer: Instant,
    pub window: Option<std::sync::Arc<Window>>,
    context: Option<softbuffer::Context<std::sync::Arc<Window>>>,
    surface: Option<softbuffer::Surface<std::sync::Arc<Window>, std::sync::Arc<Window>>>,
    /// wgpu backend; `None` while running (or falling back) on software.
    gpu: Option<GpuRenderer>,
    dynamic_mesh: crate::mesh::MeshBuilder,
    pub renderer: RendererChoice,
    pub host: String,
    pub port: u16,
    pub cache_dir: Option<std::path::PathBuf>,
    pub world_name: String,
    /// The music engine (#54): starts with the login theme, area track in game.
    pub music: crate::audio::MusicEngine,
    /// The real 530 sprite packs: the title background and logo (#57).
    pub sprites: crate::sprites::SpriteCache,
    /// The area track currently playing (change detection).
    music_area: u16,
    /// Last seen skill levels (level-up jingle detection).
    skill_levels: std::collections::HashMap<u8, u8>,
    /// Master volume before M toggles mute.
    muted: bool,
}

/// Nearest-neighbour sprite draw with a float scale (the title background
/// covers windows of any size; 1.0 draws 1:1).
fn draw_sprite_scaled(
    s: &mut Screen,
    pack: &rs2009_protocol::cache::SpritePack,
    child: usize,
    x: i32,
    y: i32,
    scale: f64,
) {
    let Some(c) = pack.children.get(child) else {
        return;
    };
    let (w, h) = (c.width as usize, c.height as usize);
    let (dw, dh) = ((w as f64 * scale) as usize, (h as f64 * scale) as usize);
    for dy in 0..dh {
        let py = y + dy as i32;
        if py < 0 || py >= s.height as i32 {
            continue;
        }
        let sy = ((dy as f64 / scale) as usize).min(h - 1);
        for dx in 0..dw {
            let px = x + dx as i32;
            if px < 0 || px >= s.width as i32 {
                continue;
            }
            let sx = ((dx as f64 / scale) as usize).min(w - 1);
            let idx = c.pixels[sy * w + sx] as usize;
            if idx == 0 {
                continue;
            }
            let Some(rgb) = pack.palette.get(idx) else {
                continue;
            };
            s.buf[py as usize * s.width + px as usize] = 0xFF_00_00_00 | (rgb & 0xFF_FF_FF);
        }
    }
}

impl App {
    pub fn new(
        host: String,
        port: u16,
        username: String,
        password: String,
        cache_dir: Option<std::path::PathBuf>,
        world_name: String,
        renderer: RendererChoice,
    ) -> Self {
        Self::with_audio(
            host, port, username, password, cache_dir, world_name, renderer, false,
        )
    }

    pub fn with_audio(
        host: String,
        port: u16,
        username: String,
        password: String,
        cache_dir: Option<std::path::PathBuf>,
        world_name: String,
        renderer: RendererChoice,
        mute: bool,
    ) -> Self {
        let music = crate::audio::MusicEngine::start(cache_dir.as_deref(), mute);
        let sprites = crate::sprites::SpriteCache::new(cache_dir.as_deref());
        Self {
            state: ClientState::Login,
            login: LoginState {
                form_open: !username.is_empty() || !password.is_empty(),
                username,
                password,
                ..Default::default()
            },
            game: None,
            session: None,
            screen: Screen::new(1024, 768),
            font: Font::embedded(),
            mouse: (0.0, 0.0),
            keys_held: HashSet::new(),
            last_frame: Instant::now(),
            next_frame: Instant::now(),
            frame_count: 0,
            fps_timer: Instant::now(),
            window: None,
            context: None,
            surface: None,
            gpu: None,
            dynamic_mesh: Default::default(),
            renderer,
            host,
            port,
            cache_dir,
            world_name,
            music,
            sprites,
            music_area: u16::MAX,
            skill_levels: Default::default(),
            muted: mute,
        }
    }

    /// Swaps the area music when the player crossed into a new area.
    fn update_area_music(&mut self) {
        let Some((x, y)) = self.game.as_ref().map(|g| (g.player.x, g.player.y)) else {
            return;
        };
        let track = crate::music_tracks::area_track(x, y);
        if track == self.music_area {
            return;
        }
        self.music_area = track;
        self.music.play_area(x, y);
    }

    fn connect(&mut self, event_loop: &ActiveEventLoop) {
        let username = self.login.username.trim().to_string();
        let password = self.login.password.clone();
        let handle = SessionHandle::spawn(self.host.clone(), self.port, username.clone(), password);
        self.session = Some(handle);
        self.login.status = "Connecting...".into();
        self.state = ClientState::Connecting;
        let _ = event_loop;
    }

    fn poll_session(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        for event in session.poll() {
            match event {
                SessionEvent::LoginOk { message, .. } => {
                    let mut game = GameState::new(
                        self.cache_dir.as_deref(),
                        self.world_name.clone(),
                        self.login.username.trim().to_string(),
                    );
                    game.mode3d = self.gpu.is_some();
                    if !message.is_empty() {
                        game.push_chat(&message);
                    }
                    self.game = Some(game);
                    self.state = ClientState::Playing;
                    // swap the login theme for the area music (#55)
                    self.music_area = u16::MAX;
                    self.update_area_music();
                }
                SessionEvent::LoginFailed(code) => {
                    self.login.status =
                        format!("Login rejected (code {code}). Check username/password.");
                    self.state = ClientState::Login;
                    self.session = None;
                }
                SessionEvent::Disconnected(reason) => {
                    if self.state == ClientState::Playing {
                        if let Some(game) = &mut self.game {
                            game.push_chat(&format!("Disconnected: {reason}"));
                        }
                    } else {
                        self.login.status = format!("Connection failed: {reason}");
                        self.state = ClientState::Login;
                    }
                    self.session = None;
                }
                other => {
                    // level-up jingle: skill packets carry the new level
                    if let SessionEvent::Skill { skill, level, .. } = &other {
                        let previous = self.skill_levels.insert(*skill, *level);
                        if previous.is_some_and(|old| old < *level) {
                            self.music.play_level_up();
                        }
                    }
                    // crossing into a new area swaps the music
                    let moved = matches!(
                        other,
                        SessionEvent::PlayerPos { .. } | SessionEvent::Region { .. }
                    );
                    if let Some(game) = &mut self.game {
                        game.handle_event(other);
                    }
                    if moved {
                        self.update_area_music();
                    }
                }
            }
        }
    }

    fn pan_camera(&mut self) {
        let Some(game) = &mut self.game else {
            return;
        };
        if game.mode3d {
            // RS-style camera: arrows orbit (yaw/pitch), wheel zooms (dist)
            let (mut d_yaw, mut d_pitch) = (0.0f32, 0.0f32);
            if self.keys_held.contains(&KeyCode::ArrowLeft) {
                d_yaw -= 0.06;
            }
            if self.keys_held.contains(&KeyCode::ArrowRight) {
                d_yaw += 0.06;
            }
            if self.keys_held.contains(&KeyCode::ArrowUp) {
                d_pitch += 0.04;
            }
            if self.keys_held.contains(&KeyCode::ArrowDown) {
                d_pitch -= 0.04;
            }
            if d_yaw != 0.0 || d_pitch != 0.0 {
                game.cam3.yaw += d_yaw;
                game.cam3.pitch += d_pitch;
                game.cam3 = game.cam3.clamped();
            }
            return;
        }
        let speed = 8.0;
        let (mut dx, mut dy) = (0.0f32, 0.0f32);
        if self.keys_held.contains(&KeyCode::ArrowLeft) || self.keys_held.contains(&KeyCode::KeyA) {
            dx -= speed;
        }
        if self.keys_held.contains(&KeyCode::ArrowRight) || self.keys_held.contains(&KeyCode::KeyD)
        {
            dx += speed;
        }
        if self.keys_held.contains(&KeyCode::ArrowUp) || self.keys_held.contains(&KeyCode::KeyW) {
            dy -= speed;
        }
        if self.keys_held.contains(&KeyCode::ArrowDown) || self.keys_held.contains(&KeyCode::KeyS) {
            dy += speed;
        }
        if dx != 0.0 || dy != 0.0 {
            game.camera.pan(dx, dy);
        }
    }

    /// Creates the softbuffer context+surface lazily (GPU mode skips it
    /// until/unless the GPU path fails at runtime).
    fn ensure_software_surface(&mut self) {
        if self.surface.is_some() || self.context.is_some() {
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };
        match softbuffer::Context::new(window.clone())
            .map_err(|err| err.to_string())
            .and_then(|context| {
                softbuffer::Surface::new(&context, window.clone())
                    .map(|surface| (context, surface))
                    .map_err(|err| err.to_string())
            }) {
            Ok((context, mut surface)) => {
                let size = window.inner_size();
                let _ = surface.resize(
                    std::num::NonZeroU32::new(size.width.max(1)).expect("w>0"),
                    std::num::NonZeroU32::new(size.height.max(1)).expect("h>0"),
                );
                self.context = Some(context);
                self.surface = Some(surface);
                tracing::info!("renderer: software (softbuffer) active");
            }
            Err(err) => tracing::warn!(%err, "softbuffer surface creation failed"),
        }
    }

    fn draw(&mut self) {
        match self.state {
            ClientState::Login | ClientState::Connecting => self.draw_login(),
            ClientState::Playing => {
                let session_alive = self.session.is_some();
                if let Some(game) = self.game.as_mut() {
                    game.fps = if self.fps_timer.elapsed().as_secs() >= 1 {
                        let fps = self.frame_count;
                        self.fps_timer = Instant::now();
                        self.frame_count = 0;
                        fps
                    } else {
                        game.fps
                    };
                    game.draw(&mut self.screen, &mut self.font);
                    if !session_alive {
                        self.screen.blend_rect(
                            0,
                            self.screen.height as i32 / 2 - 20,
                            self.screen.width as i32,
                            40,
                            BLACK,
                            180,
                        );
                    }
                }
            }
        }
        self.frame_count += 1;
    }

    fn draw_login(&mut self) {
        use crate::sprites::{SpriteCache, LOGO_NAME, TITLE_BG_GROUP};
        let screen = &mut self.screen;
        let font = &mut self.font;
        let [x, y, w, h] = title_panel(screen.width, screen.height);
        let cx = screen.width as i32 / 2;
        screen.clear(DARK);
        if let Some(pack) = self.sprites.pack(TITLE_BG_GROUP) {
            let scale = (screen.width as f64 / 956.0).max(screen.height as f64 / 503.0);
            let bx = ((screen.width as f64 - 956.0 * scale) * 0.5) as i32;
            let by = ((screen.height as f64 - 503.0 * scale) * 0.5) as i32;
            draw_sprite_scaled(screen, &pack, 0, bx, by, scale);
        }
        if let Some(logo) = self.sprites.pack_named(LOGO_NAME) {
            if let Some(child) = logo.children.first() {
                SpriteCache::draw(screen, &logo, 0, cx - child.width as i32 / 2, y - 92);
            }
        } else {
            draw_centered(screen, font, cx, y - 65, 42, GOLD, "2009Scape");
        }
        draw_stone_panel(screen, [x, y, w, h]);
        let title = match self.state {
            ClientState::Connecting => "Connecting to server...",
            _ if !self.login.form_open => "Welcome to 2009Scape",
            _ if self.login.new_user => "Create a new character",
            _ => "Log in to your account",
        };
        draw_centered(screen, font, cx, y + 18, 20, GOLD, title);
        if self.login.form_open {
            let fields = [title_field(x, y, false), title_field(x, y, true)];
            let password = self.login.masked_password();
            for (i, (field, label, value)) in [
                (fields[0], "Username", self.login.username.as_str()),
                (fields[1], "Password", password.as_str()),
            ]
            .into_iter()
            .enumerate()
            {
                let [fx, fy, fw, fh] = field;
                let focus = self.login.focus_password == (i == 1);
                screen.fill_rect(fx, fy, fw, fh, pack(32, 26, 19));
                screen.rect_outline(fx, fy, fw, fh, if focus { GOLD } else { GRAY });
                font.draw(screen, fx - 91, fy + 4, 14, WHITE, true, label);
                let value = font.fit_prefix(14, false, value, fw - 14);
                font.draw(screen, fx + 7, fy + 4, 14, WHITE, false, value);
            }
            draw_title_button(
                screen,
                font,
                &mut self.sprites,
                title_button(x, y, false),
                "Login",
            );
            draw_title_button(
                screen,
                font,
                &mut self.sprites,
                title_button(x, y, true),
                "Cancel",
            );
        } else {
            draw_centered(
                screen,
                font,
                cx,
                y + 66,
                15,
                WHITE,
                "Choose how you want to start.",
            );
            draw_title_button(
                screen,
                font,
                &mut self.sprites,
                title_button(x, y, false),
                "New User",
            );
            draw_title_button(
                screen,
                font,
                &mut self.sprites,
                title_button(x, y, true),
                "Existing User",
            );
        }
        if !self.login.status.is_empty() {
            let status = font.fit_prefix(13, false, &self.login.status, w - 24);
            draw_centered(screen, font, cx, y + h - 24, 13, WHITE, status);
        }
    }

    fn click_title(&mut self, event_loop: &ActiveEventLoop) {
        if self.state != ClientState::Login {
            return;
        }
        let [x, y, ..] = title_panel(self.screen.width, self.screen.height);
        let left = hit_rect(title_button(x, y, false), self.mouse);
        let right = hit_rect(title_button(x, y, true), self.mouse);
        if !self.login.form_open {
            if left || right {
                self.login.form_open = true;
                self.login.new_user = left;
            }
        } else if left && self.login.ready() {
            self.connect(event_loop);
        } else if right {
            self.login.form_open = false;
            self.login.password.clear();
            self.login.status.clear();
        } else if hit_rect(title_field(x, y, false), self.mouse) {
            self.login.focus_password = false;
        } else if hit_rect(title_field(x, y, true), self.mouse) {
            self.login.focus_password = true;
        }
    }

    fn handle_key(&mut self, key: KeyCode, text: Option<&str>, event_loop: &ActiveEventLoop) {
        match self.state {
            ClientState::Login => match key {
                KeyCode::Tab => self.login.toggle_field(),
                KeyCode::Backspace => self.login.backspace(),
                KeyCode::Escape => {
                    self.login.form_open = false;
                    self.login.password.clear();
                    self.login.status.clear();
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if !self.login.form_open {
                        self.login.form_open = true;
                    } else if self.login.ready() && self.session.is_none() {
                        self.connect(event_loop);
                    }
                }
                _ if self.login.form_open => {
                    if let Some(text) = text {
                        for ch in text.chars() {
                            if !ch.is_control() {
                                self.login.type_char(ch);
                            }
                        }
                    }
                }
                _ => {}
            },
            ClientState::Connecting => {}
            ClientState::Playing => {
                if let Some(game) = self
                    .game
                    .as_mut()
                    .filter(|game| game.tutorial_step == Some(0))
                {
                    if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
                        if let (Some(session), Some(design)) = (&self.session, game.setup.next()) {
                            session.send(Command::CharacterDesign(design));
                        }
                    } else if key == KeyCode::Escape {
                        event_loop.exit();
                    }
                    return;
                }
                let game = self.game.as_mut().expect("playing state has a game");
                match key {
                    KeyCode::F3 => {
                        game.show_debug = !game.show_debug;
                    }
                    KeyCode::Backspace => game.backspace(),
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        if game.chat_open {
                            if let Some(cmd) = game.submit_chat() {
                                if let Command::Chat(text) = &cmd {
                                    game.push_chat(&format!("You: {text}"));
                                }
                                self.session.as_ref().map(|s| s.send(cmd));
                            }
                        } else if game.notes_open {
                            game.notes_newline();
                        } else {
                            game.chat_open = true;
                        }
                    }
                    KeyCode::Escape => {
                        if game.chat_open {
                            game.chat_open = false;
                            game.chat_input.clear();
                        } else if game.dialogue.is_some() {
                            game.dialogue = None;
                        } else if game.trade.is_some() || game.trade_request.is_some() {
                            let action = if game.trade.is_some() {
                                rs2009_protocol::packets::trade_action::DECLINE
                            } else {
                                rs2009_protocol::packets::trade_action::DECLINE_REQUEST
                            };
                            game.trade = None;
                            game.trade_request = None;
                            self.session.as_ref().map(|s| {
                                s.send(Command::TradeAction {
                                    action,
                                    index: 0,
                                    amount: 0,
                                })
                            });
                        } else if game.shop.is_some() {
                            game.shop = None;
                        } else if game.bank_open {
                            game.bank_open = false;
                        } else if game.quest_open {
                            game.quest_open = false;
                        } else if game.skills_open {
                            game.skills_open = false;
                        } else if game.equipment_open {
                            game.equipment_open = false;
                        } else if game.price_open {
                            game.price_open = false;
                        } else if game.notes_open {
                            game.notes_open = false;
                        }
                    }
                    KeyCode::KeyI if !game.chat_open => {
                        game.inv_open = !game.inv_open;
                    }
                    KeyCode::KeyB if !game.chat_open => {
                        game.bank_open = !game.bank_open;
                        if game.bank_open {
                            game.shop = None;
                            game.quest_open = false;
                            // ask the server for the bank snapshot
                            self.session
                                .as_ref()
                                .map(|s| s.send(Command::Chat("::bank".into())));
                        }
                    }
                    KeyCode::KeyQ if !game.chat_open => {
                        game.quest_open = !game.quest_open;
                        if game.quest_open {
                            game.bank_open = false;
                        }
                    }
                    KeyCode::KeyJ if !game.chat_open => {
                        game.music_open = !game.music_open;
                        if game.music_open {
                            game.bank_open = false;
                            game.quest_open = false;
                        }
                    }
                    KeyCode::KeyP if !game.chat_open => {
                        game.price_open = !game.price_open;
                    }
                    KeyCode::KeyN if !game.chat_open => {
                        game.notes_open = !game.notes_open;
                    }
                    KeyCode::KeyM if !game.chat_open => {
                        self.muted = !self.muted;
                        self.music.set_volume(u32::from(!self.muted) * 70);
                        if let Some(game) = &mut self.game {
                            game.push_chat(if self.muted {
                                "Music muted.".into()
                            } else {
                                "Music unmuted.".into()
                            });
                        }
                    }
                    KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4
                        if game.dialogue.is_some() && !game.chat_open =>
                    {
                        let digit = match key {
                            KeyCode::Digit1 => 0u8,
                            KeyCode::Digit2 => 1,
                            KeyCode::Digit3 => 2,
                            KeyCode::Digit4 => 3,
                            _ => 0,
                        };
                        if let Some(view) = game.dialogue.as_ref() {
                            if (digit as usize) < view.options.len() {
                                let cmd = Command::DialogueChoice(digit);
                                self.session.as_ref().map(|s| s.send(cmd));
                            } else {
                                game.dialogue = None;
                            }
                        }
                    }
                    KeyCode::KeyX if !game.chat_open && game.shop.is_some() => {
                        // close the shop
                        if let Some(game) = self.game.as_mut() {
                            game.shop = None;
                        }
                    }
                    KeyCode::KeyX if !game.chat_open && game.trade.is_some() => {
                        game.trade = None;
                        self.session.as_ref().map(|s| {
                            s.send(Command::TradeAction {
                                action: rs2009_protocol::packets::trade_action::DECLINE,
                                index: 0,
                                amount: 0,
                            })
                        });
                    }
                    _ => {
                        if game.chat_open || game.notes_open {
                            if let Some(text) = text {
                                for ch in text.chars() {
                                    if !ch.is_control() {
                                        game.type_char(ch);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("2009Scape — Rust singleplayer")
            .with_inner_size(LogicalSize::new(1024.0, 768.0))
            .with_min_inner_size(LogicalSize::new(640.0, 480.0))
            .with_resizable(true);
        let window = std::sync::Arc::new(event_loop.create_window(attrs).expect("create window"));
        let size = window.inner_size();
        self.screen
            .resize(size.width as usize, size.height as usize);
        self.window = Some(window);

        if self.renderer != RendererChoice::Software {
            match GpuRenderer::new(self.window.clone().expect("window just set")) {
                Some(gpu) => {
                    tracing::info!("renderer: wgpu GPU backend active");
                    self.gpu = Some(gpu);
                }
                None => {
                    if self.renderer == RendererChoice::Gpu {
                        tracing::warn!("--renderer gpu requested but no usable adapter; falling back to software");
                    } else {
                        tracing::info!("no GPU adapter; using the software renderer");
                    }
                }
            }
        }
        if self.gpu.is_none() {
            self.ensure_software_surface();
        }
        // the title-screen theme, like the Java client
        self.music.play_jukebox(crate::audio::track::SCAPE_MAIN);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    self.screen
                        .resize(size.width as usize, size.height as usize);
                    if let Some(surface) = &mut self.surface {
                        let _ = surface.resize(
                            std::num::NonZeroU32::new(size.width).unwrap(),
                            std::num::NonZeroU32::new(size.height).unwrap(),
                        );
                    }
                    if let Some(gpu) = &mut self.gpu {
                        gpu.resize(size.width, size.height);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as f32, position.y as f32);
                if let Some(game) = &mut self.game {
                    game.mouse = self.mouse;
                }
                // the cursor follows the hover target (issue #92):
                // crosshair over an attackable NPC, hand over talk/pickup
                if self.state == ClientState::Playing {
                    if let (Some(game), Some(window)) = (&mut self.game, &self.window) {
                        let (w, h) = (self.screen.width as f32, self.screen.height as f32);
                        let icon = match game.hover_kind(w, h, self.mouse.0, self.mouse.1) {
                            crate::game::HoverKind::Attack => CursorIcon::Crosshair,
                            crate::game::HoverKind::Talk => CursorIcon::Pointer,
                            crate::game::HoverKind::Pickup => CursorIcon::Grab,
                            crate::game::HoverKind::Object => CursorIcon::Pointer,
                            crate::game::HoverKind::Default => CursorIcon::Default,
                        };
                        window.set_cursor_icon(icon);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(game) = &mut self.game {
                    let factor = match delta {
                        MouseScrollDelta::LineDelta(_, lines) => {
                            if lines > 0.0 {
                                1.15
                            } else {
                                0.87
                            }
                        }
                        MouseScrollDelta::PixelDelta(pos) => {
                            if pos.y > 0.0 {
                                1.15
                            } else {
                                0.87
                            }
                        }
                    };
                    if game.mode3d {
                        // 3D: wheel pulls the orbit closer / farther
                        game.cam3.dist = (game.cam3.dist / factor).clamp(4.0, 40.0);
                    } else {
                        game.camera.zoom_by(factor);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if self.state == ClientState::Playing {
                    let right = button == MouseButton::Right;
                    if let (Some(game), Some(session)) = (&mut self.game, &self.session) {
                        let (w, h) = (self.screen.width as f32, self.screen.height as f32);
                        if game.tutorial_step == Some(0) {
                            if !right {
                                if let Some(design) = game.setup.click(
                                    self.screen.width,
                                    self.screen.height,
                                    self.mouse,
                                ) {
                                    session.send(Command::CharacterDesign(design));
                                }
                            }
                            return;
                        }
                        // an open context menu swallows the next click (#57)
                        if game.menu.is_some() {
                            let cmd = if right {
                                game.menu = None; // right-click again: rebuild below
                                None
                            } else {
                                game.menu_pick(
                                    self.screen.width as i32,
                                    self.screen.height as i32,
                                    self.mouse.0,
                                    self.mouse.1,
                                )
                            };
                            if let Some(cmd) = cmd {
                                session.send(cmd);
                            }
                            return;
                        }
                        // the real tab strip (issue #57)
                        if !right {
                            if let Some(tab) = game.tab_hit(
                                self.screen.width as i32,
                                self.screen.height as i32,
                                self.mouse.0,
                                self.mouse.1,
                            ) {
                                if let Some(cmd) = game.toggle_tab(tab) {
                                    session.send(cmd);
                                }
                                return;
                            }
                        }
                        if !right {
                            if hit_rect(GameState::run_orb(w as i32), self.mouse) {
                                game.run_enabled = !game.run_enabled;
                                if game.run_enabled && game.tutorial_step.is_some() {
                                    session.send(Command::TutorialInput(
                                        rs2009_protocol::packets::TutorialInput::Run,
                                    ));
                                }
                                return;
                            }
                            let (hit, cmd) = game.click_extra_tab(w as i32, h as i32, self.mouse);
                            if hit {
                                if let Some(cmd) = cmd {
                                    session.send(cmd);
                                }
                                return;
                            }
                        }
                        // the minimap walks on click (before other routing)
                        let mut cmd = None;
                        if !right {
                            if let Some((tx, ty)) = game.minimap_click(
                                self.screen.width as i32,
                                self.mouse.0,
                                self.mouse.1,
                            ) {
                                cmd = Some(Command::Walk {
                                    x: tx,
                                    y: ty,
                                    run: game.run_enabled,
                                });
                            }
                        }
                        // the item panel swallows clicks next
                        let cmd = match cmd {
                            Some(c) => Some(c),
                            None => game.click_panel(w, h, self.mouse.0, self.mouse.1, right),
                        };
                        if cmd.is_none()
                            && !right
                            && game.design.is_some_and(|design| design.one_button)
                        {
                            game.build_menu(w, h, self.mouse.0, self.mouse.1);
                            return;
                        }
                        let cmd = match cmd {
                            Some(cmd) => Some(cmd),
                            None if !right => game.click(w, h, self.mouse.0, self.mouse.1, false),
                            None => None,
                        };
                        // right-click with no action: open the Java-style
                        // context menu at the cursor (#57) — unless the
                        // panel already opened an item menu (#92)
                        if cmd.is_none() && right && game.menu.is_none() {
                            game.build_menu(w, h, self.mouse.0, self.mouse.1);
                            return;
                        }
                        if cmd.is_none() && right {
                            return;
                        }
                        if let Some(cmd) = cmd {
                            // the jukebox stays client-side
                            if let Command::PlayMusic(track) = cmd {
                                self.music.play_jukebox(track);
                                if let Some(game) = &mut self.game {
                                    let name = crate::music_tracks::JUKEBOX
                                        .iter()
                                        .find(|(id, _)| *id == track)
                                        .map(|(_, name)| *name)
                                        .unwrap_or("track");
                                    game.push_chat(&format!("Now playing: {name}."));
                                }
                                return;
                            }
                            if let Some(game) = self.game.as_mut() {
                                if matches!(cmd, Command::AttackNpc(_)) {
                                    game.player_anim.play_attack();
                                }
                            }
                            session.send(cmd);
                        }
                    }
                } else if button == MouseButton::Left {
                    self.click_title(event_loop);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        text,
                        state,
                        ..
                    },
                ..
            } => match state {
                ElementState::Pressed => {
                    self.keys_held.insert(code);
                    self.handle_key(code, text.as_deref(), event_loop);
                }
                ElementState::Released => {
                    self.keys_held.remove(&code);
                }
            },
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let elapsed = now.saturating_duration_since(self.last_frame);
                self.last_frame = now;
                self.next_frame = now
                    + if self.state == ClientState::Playing {
                        FRAME
                    } else {
                        TITLE_FRAME
                    };
                self.poll_session();
                if let Some(game) = self.game.as_mut() {
                    // Use time between frames, not the cost of painting the HUD.
                    game.frame_delta_ms = (elapsed.as_secs_f32() * 1000.0).min(250.0);
                }
                self.pan_camera();
                if let Some(game) = self.game.as_mut().filter(|game| game.mode3d) {
                    // Project HUD labels using the same camera as the world pass.
                    let ground =
                        game.map
                            .corner_height(game.player.x, game.player.y, game.player.plane);
                    game.cam3.target = [
                        game.player.x as f32 + 0.5,
                        ground,
                        game.player.y as f32 + 0.5,
                    ];
                }
                self.draw();
                let mut lost_gpu = false;
                if let Some(gpu) = self.gpu.as_mut() {
                    let (w, h) = (self.screen.width, self.screen.height);
                    let aspect = self.screen.width as f32 / self.screen.height.max(1) as f32;
                    if let Some(game) = self.game.as_mut() {
                        // terrain + static objects: rebuild only when the
                        // region anchor moves
                        let anchor = game.current_anchor();
                        if game.terrain_anchor != Some(anchor) {
                            game.terrain_anchor = Some(anchor);
                            let terrain = game.terrain_mesh();
                            gpu.upload_terrain(&terrain.verts, &terrain.idx);
                        }
                        let objects_anchor = game.current_objects_anchor();
                        if game.objects_anchor != Some(objects_anchor) {
                            game.objects_anchor = Some(objects_anchor);
                            let objects = game.objects_mesh();
                            gpu.upload_objects(&objects.verts, &objects.idx);
                        }
                        // entities: every frame
                        game.build_markers(&mut self.dynamic_mesh);
                        gpu.upload_markers(&self.dynamic_mesh.verts, &self.dynamic_mesh.idx);
                        gpu.set_camera(&game.cam3.view_proj(aspect));
                    }
                    gpu.upload_hud(&self.screen.buf, w, h);
                    if let Err(err) = gpu.render() {
                        tracing::warn!(
                            ?err,
                            "GPU frame failed; switching to the software renderer"
                        );
                        lost_gpu = true;
                    }
                } else if let Some(surface) = &mut self.surface {
                    if let Ok(mut buffer) = surface.buffer_mut() {
                        for (dst, src) in buffer.iter_mut().zip(self.screen.buf.iter()) {
                            *dst = *src;
                        }
                        let _ = buffer.present();
                    }
                }
                if lost_gpu {
                    self.gpu = None;
                    if let Some(game) = self.game.as_mut() {
                        game.mode3d = false;
                        game.terrain_anchor = None;
                    }
                    self.ensure_software_surface();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            let now = Instant::now();
            if now >= self.next_frame {
                window.request_redraw();
                // Cap the wakeup even if the platform coalesces the redraw.
                self.next_frame = now + FRAME;
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        }
    }
}

fn title_panel(w: usize, h: usize) -> [i32; 4] {
    [w as i32 / 2 - 192, (h as i32 / 2 - 68).max(100), 384, 218]
}

fn title_button(x: i32, y: i32, right: bool) -> [i32; 4] {
    [x + if right { 201 } else { 35 }, y + 142, 148, 40]
}

fn title_field(x: i32, y: i32, password: bool) -> [i32; 4] {
    [x + 126, y + if password { 97 } else { 58 }, 218, 27]
}

pub(crate) fn hit_rect([x, y, w, h]: [i32; 4], (sx, sy): (f32, f32)) -> bool {
    let (sx, sy) = (sx as i32, sy as i32);
    (x..x + w).contains(&sx) && (y..y + h).contains(&sy)
}

pub(crate) fn draw_centered(
    screen: &mut Screen,
    font: &mut Font,
    center: i32,
    y: i32,
    size: u8,
    color: u32,
    text: &str,
) {
    let width = font.width(size, text);
    font.draw(screen, center - width / 2, y, size, color, false, text);
}

pub(crate) fn draw_stone_panel(screen: &mut Screen, [x, y, w, h]: [i32; 4]) {
    screen.fill_rect(x, y, w, h, pack(66, 53, 39));
    screen.rect_outline(x, y, w, h, pack(34, 26, 19));
    screen.rect_outline(x + 2, y + 2, w - 4, h - 4, pack(131, 109, 79));
    screen.rect_outline(x + 6, y + 6, w - 12, h - 12, pack(88, 71, 53));
}

fn draw_title_button(
    screen: &mut Screen,
    font: &mut Font,
    sprites: &mut crate::sprites::SpriteCache,
    rect: [i32; 4],
    name: &str,
) {
    let [x, y, w, h] = rect;
    if let Some(sprite) = sprites.pack_named(crate::sprites::TITLE_BUTTON_NAME) {
        crate::sprites::SpriteCache::draw(screen, &sprite, 0, x, y);
    } else {
        draw_stone_panel(screen, rect);
    }
    draw_centered(screen, font, x + w / 2, y + (h - 15) / 2, 15, GOLD, name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_state_typing_and_masking() {
        let mut l = LoginState::default();
        for ch in "playe".chars() {
            l.type_char(ch);
        }
        assert_eq!(l.username, "playe");
        assert_eq!(l.masked_password(), "");
        l.toggle_field();
        for ch in "secret".chars() {
            l.type_char(ch);
        }
        assert_eq!(l.password, "secret");
        assert_eq!(l.masked_password(), "******");
        l.backspace();
        assert_eq!(l.password, "secre");
        assert!(l.ready());
        l.backspace();
        l.backspace();
        l.backspace();
        l.backspace();
        l.backspace();
        l.backspace();
        assert_eq!(l.password, "");
        assert!(!l.ready(), "empty password is not ready");
    }
}
