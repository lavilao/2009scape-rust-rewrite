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
    pub(crate) menu: crate::title::Menu,
    pub username: String,
    pub password: String,
    pub focus_password: bool,
    pub form_open: bool,
    pub(crate) new_user: bool,
    pub status: String,
}

impl LoginState {
    pub fn type_char(&mut self, ch: char) {
        let field = if self.focus_password {
            &mut self.password
        } else {
            &mut self.username
        };
        if field.len() + ch.len_utf8() <= 24 {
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
        "*".repeat(self.password.chars().count())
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
    pub rt4: Option<crate::session::Rt4Config>,
    pub cache_dir: Option<std::path::PathBuf>,
    pub world_name: String,
    /// The music engine (#54): starts with the login theme, area track in game.
    pub music: crate::audio::MusicEngine,
    effects: Option<crate::audio::effects::Effects>,
    /// The real 530 sprite packs: the title background and logo (#57).
    pub sprites: crate::sprites::SpriteCache,
    /// Last requested track (change detection), independent of decoder success.
    music_area: u16,
    /// Last seen skill levels (level-up jingle detection).
    skill_levels: std::collections::HashMap<u8, u8>,
    /// Master volume (0 is muted).
    volume: u32,
    start_muted: bool,
    title_scene: Option<Screen>,
    restored_size: Option<winit::dpi::PhysicalSize<u32>>,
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
        let effects = if mute {
            None
        } else {
            crate::audio::effects::Effects::start(cache_dir.as_deref())
        };
        let sprites = crate::sprites::SpriteCache::new(cache_dir.as_deref());
        Self {
            state: ClientState::Login,
            login: LoginState {
                menu: crate::title::Menu {
                    spanish: ["LC_ALL", "LC_MESSAGES", "LANG"]
                        .iter()
                        .filter_map(|name| std::env::var(name).ok())
                        .find(|s| !s.is_empty())
                        .is_some_and(|s| s.starts_with("es")),
                    options: rs2009_protocol::options::Options {
                        music: if mute { 0 } else { 70 },
                        ..Default::default()
                    },
                    ..Default::default()
                },
                username,
                password,
                ..Default::default()
            },
            game: None,
            session: None,
            rt4: None,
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
            effects,
            sprites,
            music_area: u16::MAX,
            skill_levels: Default::default(),
            start_muted: mute,
            volume: if mute { 0 } else { 70 },
            title_scene: None,
            restored_size: None,
        }
    }

    /// Swaps the area music when the player crossed into a new area.
    fn update_area_music(&mut self) {
        use crate::game::jukebox::Mode;
        let Some(g) = self.game.as_mut() else { return };
        let (x, y) = (g.player.x, g.player.y);
        let Some(track) = g.jukebox.requested(x, y) else {
            self.music.stop();
            self.music_area = u16::MAX;
            g.jukebox.playing = None;
            return;
        };
        if track == self.music_area {
            return;
        }
        self.music_area = track;
        g.jukebox.playing = None;
        if g.jukebox.mode == Mode::Auto {
            self.music.play_area(x, y);
        } else {
            self.music.play_jukebox(track);
        }
    }

    fn connect(&mut self, event_loop: &ActiveEventLoop) {
        let username = self.login.username.trim().to_string();
        let password = self.login.password.clone();
        let handle = SessionHandle::connect(
            self.host.clone(),
            self.port,
            username.clone(),
            password,
            self.rt4.clone(),
        );
        self.session = Some(handle);
        self.login.status = "Connecting...".into();
        self.state = ClientState::Connecting;
        let _ = event_loop;
    }

    fn return_to_menu(&mut self) {
        // Dropping the session requests a graceful logout on the network thread.
        self.session = None;
        if let Some(game) = self.game.take() {
            self.login.menu.options = game.options;
            self.music.play_jukebox(crate::audio::track::SCAPE_MAIN);
        }
        self.skill_levels.clear();
        self.keys_held.clear();
        self.login.back();
        self.state = ClientState::Login;
    }

    fn poll_session(&mut self) {
        if let (Some(effects), Some(game)) = (&self.effects, &self.game) {
            effects.volume(game.options.effects);
        }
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
                    game.apply_options(self.login.menu.options);
                    self.login.password.clear();
                    self.title_scene = None;
                    if !message.is_empty() {
                        game.push_chat(&message);
                    }
                    self.game = Some(game);
                    self.state = ClientState::Playing;
                    // swap the login theme for the area music (#55)
                    self.music_area = u16::MAX;
                    self.update_area_music();
                }
                SessionEvent::Options(saved) => {
                    let options = self.login.menu.merge(saved);
                    if options != saved {
                        if let Some(handle) = &self.session {
                            handle.send(Command::Options(options));
                        }
                    }
                    self.login.menu.changed = 0;
                    if let Some(game) = &mut self.game {
                        game.apply_options(options);
                    }
                }
                SessionEvent::LoginFailed(code) => {
                    let message = match code {
                        3 => self.login.menu.choose(
                            "Check your username and password.",
                            "Revisa el usuario y la contraseña.",
                        ),
                        5 => self.login.menu.choose(
                            "Already logged in. Try again shortly.",
                            "Sesión activa. Inténtalo en unos segundos.",
                        ),
                        _ => self
                            .login
                            .menu
                            .choose("Login rejected.", "Acceso rechazado."),
                    };
                    self.login.status = format!("{message} ({code})");
                    self.login.password.clear();
                    self.login.menu.selected = 1;
                    self.login.focus_password = true;
                    self.state = ClientState::Login;
                    self.session = None;
                    break;
                }
                SessionEvent::Disconnected(reason) => {
                    tracing::info!(%reason, "session ended");
                    if self.state == ClientState::Playing {
                        self.return_to_menu();
                        self.login.status = self
                            .login
                            .menu
                            .choose(
                                "Connection lost. Select Play to retry.",
                                "Conexión perdida. Pulsa Jugar para volver.",
                            )
                            .into();
                    } else {
                        self.login.status = self
                            .login
                            .menu
                            .choose(
                                "Could not connect. Check the server.",
                                "No se pudo conectar al servidor.",
                            )
                            .into();
                        self.state = ClientState::Login;
                        self.session = None;
                    }
                    break;
                }
                other => {
                    let mut level_up = false;
                    // level-up jingle: skill packets carry the new level
                    if let SessionEvent::Skill { skill, level, xp } = &other {
                        let previous = self.skill_levels.insert(*skill, *level);
                        if previous.is_some()
                            && self
                                .game
                                .as_ref()
                                .and_then(|g| g.skills.get(usize::from(*skill)))
                                .is_some_and(|state| state.gained_level(*level, *xp))
                        {
                            level_up = true;
                            if self.game.as_ref().is_some_and(|game| {
                                game.jukebox.mode != crate::game::jukebox::Mode::Stopped
                            }) {
                                self.music.play_level_up(*skill, *level);
                            }
                        }
                    }
                    // crossing into a new area swaps the music
                    let moved = matches!(
                        other,
                        SessionEvent::PlayerPos { .. } | SessionEvent::Region { .. }
                    );
                    if let Some(game) = &mut self.game {
                        if let Some(effects) = &self.effects {
                            effects.on_event(game, &other, level_up);
                        }
                        game.handle_event(other);
                    }
                    if moved
                        && self
                            .game
                            .as_ref()
                            .is_some_and(|g| g.jukebox.mode == crate::game::jukebox::Mode::Auto)
                    {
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
        if game.atlas.is_some() {
            return;
        }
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

    fn sync_options(&mut self) {
        let options = self
            .game
            .as_ref()
            .map(|g| g.options)
            .unwrap_or(self.login.menu.options);
        if self.login.menu.changed & 1 != 0 {
            self.start_muted = false;
        }
        let volume = if self.start_muted {
            0
        } else {
            u32::from(options.music)
        };
        if self.volume != volume {
            self.volume = volume;
            self.music.set_volume(self.volume);
        }
        if let Some(window) = &self.window {
            if options.fixed && self.restored_size.is_none() {
                self.restored_size = Some(window.inner_size());
                window.set_resizable(false);
                let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(765, 503));
            } else if !options.fixed {
                if let Some(size) = self.restored_size.take() {
                    window.set_resizable(true);
                    let _ = window.request_inner_size(size);
                }
            }
        }
    }
    fn draw_login(&mut self) {
        crate::title::draw(
            &mut self.screen,
            &mut self.font,
            &mut self.sprites,
            &mut self.title_scene,
            &self.login,
            self.state == ClientState::Connecting,
            self.mouse,
        );
    }
    fn title_action(&mut self, action: Option<crate::title::Action>, event_loop: &ActiveEventLoop) {
        match action {
            Some(crate::title::Action::Submit) => self.connect(event_loop),
            Some(crate::title::Action::Quit) => event_loop.exit(),
            _ => self.sync_options(),
        }
    }
    fn click_title(&mut self, event_loop: &ActiveEventLoop) {
        if self.state == ClientState::Login {
            let action = self
                .login
                .menu_click(self.screen.width, self.screen.height, self.mouse);
            self.title_action(action, event_loop);
        }
    }
    fn handle_key(&mut self, key: KeyCode, text: Option<&str>, event_loop: &ActiveEventLoop) {
        match self.state {
            ClientState::Login => {
                let action = self.login.menu_key(key, text);
                self.title_action(action, event_loop);
            }
            ClientState::Connecting if key == KeyCode::Escape => self.return_to_menu(),
            ClientState::Connecting => {}
            ClientState::Playing if key == KeyCode::F10 => self.return_to_menu(),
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
                        self.return_to_menu();
                    }
                    return;
                }
                let game = self.game.as_mut().expect("playing state has a game");
                if game.atlas.is_some() {
                    game.atlas_key(key);
                    return;
                }
                if game.bank_open && game.bank_ui.editing() {
                    if let Some(cmd) = game.bank_key(key, text) {
                        if let Some(session) = &self.session {
                            session.send(cmd);
                        }
                    }
                    return;
                }
                if game.exchange.open {
                    game.exchange.key(key, text);
                    return;
                }
                match key {
                    KeyCode::F3 => {
                        game.show_debug = !game.show_debug;
                    }
                    KeyCode::Backspace => game.backspace(),
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        if game.chat_open {
                            if let Some(cmd) = game.submit_chat() {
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
                        self.start_muted = false;
                        self.volume = if self.volume == 0 { 70 } else { 0 };
                        game.options.music = self.volume as u8;
                        if let Some(handle) = &self.session {
                            handle.send(Command::Options(game.options));
                        }
                        self.music.set_volume(self.volume);
                        if let Some(game) = &mut self.game {
                            game.push_chat(if self.volume == 0 {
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
            match GpuRenderer::new(
                self.window.clone().expect("window just set"),
                self.cache_dir.as_deref(),
            ) {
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
            WindowEvent::Focused(false) => {
                self.keys_held.clear();
                if let Some(atlas) = self.game.as_mut().and_then(|game| game.atlas.as_mut()) {
                    atlas.release();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as f32, position.y as f32);
                if let Some(game) = &mut self.game {
                    game.mouse = self.mouse;
                    if let Some(atlas) = &mut game.atlas {
                        atlas.motion(self.mouse);
                    }
                }
                // the cursor follows the hover target (issue #92):
                // crosshair over an attackable NPC, hand over talk/pickup
                if self.state == ClientState::Playing {
                    if let (Some(game), Some(window)) = (&mut self.game, &self.window) {
                        let (w, h) = (self.screen.width as f32, self.screen.height as f32);
                        let hover = if game.atlas.is_some()
                            || game.menu.is_some()
                            || game.hud_contains(w as i32, h as i32, self.mouse)
                        {
                            crate::game::HoverKind::Default
                        } else {
                            game.hover_kind(w, h, self.mouse.0, self.mouse.1)
                        };
                        let icon = match hover {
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
                    let up = match delta {
                        MouseScrollDelta::LineDelta(_, dy) => dy > 0.,
                        MouseScrollDelta::PixelDelta(pos) => pos.y > 0.,
                    };
                    if let Some(atlas) = &mut game.atlas {
                        let offset = (
                            self.mouse.0 - (self.screen.width / 2) as f32,
                            self.mouse.1 - (self.screen.height / 2) as f32,
                        );
                        atlas.zoom_at(up, offset);
                        return;
                    }
                    if game
                        .music_input(self.screen.width as i32, self.mouse, Some(up), false)
                        .0
                    {
                        return;
                    }
                    if game.quest_scroll(self.screen.width as i32, self.mouse, up) {
                        return;
                    }
                    if game.bank_scroll(self.screen.width as i32, self.mouse, up) {
                        return;
                    }
                    if game.hud_contains(
                        self.screen.width as i32,
                        self.screen.height as i32,
                        self.mouse,
                    ) {
                        return;
                    }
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
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(atlas) = self.game.as_mut().and_then(|game| game.atlas.as_mut()) {
                    atlas.release();
                    return;
                }
                if let (Some(game), Some(session)) = (&mut self.game, &self.session) {
                    if let Some(cmd) = game.bank_release(self.screen.width as i32, self.mouse) {
                        session.send(cmd);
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
                        if game.atlas_press(
                            w as i32,
                            h as i32,
                            self.mouse,
                            button == MouseButton::Left,
                        ) {
                            return;
                        }
                        if game.exchange.open {
                            if !right {
                                if let Some(cmd) =
                                    game.exchange_click(w as i32, h as i32, self.mouse)
                                {
                                    session.send(cmd);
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
                        let (hit, cmd) = game.bank_press(w as i32, self.mouse, right);
                        if hit {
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
                            if hit_rect(
                                game.orb_rect(crate::hud_icons::Orb::Run, w as i32),
                                self.mouse,
                            ) {
                                game.run_enabled = !game.run_enabled;
                                if game.run_enabled && game.tutorial_step.is_some() {
                                    session.send(Command::TutorialInput(
                                        rs2009_protocol::packets::TutorialInput::Run,
                                    ));
                                }
                                return;
                            }
                            if game.status_orb_hit(w as i32, self.mouse) {
                                return;
                            }
                            let last_music = game.options.music;
                            let (hit, cmd) = game.click_extra_tab(w as i32, h as i32, self.mouse);
                            if game.options.music != last_music {
                                self.start_muted = false;
                            }
                            if matches!(cmd, Some(Command::Logout)) {
                                self.return_to_menu();
                                return;
                            }
                            if hit {
                                if let Some(cmd) = cmd {
                                    session.send(cmd);
                                }
                                return;
                            }
                        }
                        let (hit, mode) = game.music_input(w as i32, self.mouse, None, right);
                        if hit {
                            if let Some(mode) = mode {
                                game.jukebox.mode = mode;
                                self.music_area = u16::MAX;
                                self.update_area_music();
                            }
                            return;
                        }
                        let (hit, command) = game.journal_press(w as i32, self.mouse, right);
                        if hit {
                            if let Some(command) = command {
                                session.send(command);
                            }
                            return;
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
                        // Panels drawn over the chat retain their actions.
                        // Empty chat paper and footer clicks stop here before
                        // either one-button menus or world interaction.
                        if cmd.is_none() && game.hud_contains(w as i32, h as i32, self.mouse) {
                            return;
                        }
                        if cmd.is_none()
                            && game.using_item.is_none()
                            && !right
                            && game.options.one_button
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
                    if !self.game.as_ref().is_some_and(|game| game.atlas.is_some()) {
                        self.keys_held.insert(code);
                    }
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
                self.sync_options();
                if let Some(game) = self.game.as_mut() {
                    if game.jukebox.mode != crate::game::jukebox::Mode::Stopped {
                        game.jukebox.playing = self.music.playing();
                    }
                    // Use time between frames, not the cost of painting the HUD.
                    game.frame_delta_ms = (elapsed.as_secs_f32() * 1000.0).min(250.0);
                }
                self.pan_camera();
                if let Some(game) = self.game.as_mut().filter(|game| game.mode3d) {
                    // Advance the actors and camera once before projecting HUD labels.
                    game.build_markers(&mut self.dynamic_mesh);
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
                        gpu.upload_markers(&self.dynamic_mesh.verts, &self.dynamic_mesh.idx);
                        gpu.set_camera(&game.cam3.view_proj(aspect), game.options.light());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_input_shield_covers_paper_and_footer_without_covering_world_or_tabs() {
        let game = GameState::new(None, "test".into(), "tester".into());
        for (width, height) in [(640, 480), (765, 503), (1024, 768)] {
            let [x, y, w, h] =
                crate::hud_icons::chatbox_rect(width, height, GameState::TAB_STRIP_H);
            for mouse in [
                (x as f32, y as f32),
                ((x + w - 1) as f32, (y + 141) as f32),
                ((x + 10) as f32, (y + h - 1) as f32),
            ] {
                assert!(game.hud_contains(width, height, mouse));
            }
            for mouse in [
                (10.0, (y - 1) as f32),
                ((x + w) as f32, (y + 10) as f32),
                (10.0, (y + h) as f32),
                (10.0, (height - 1) as f32),
            ] {
                assert!(!game.hud_contains(width, height, mouse));
            }
        }
    }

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
