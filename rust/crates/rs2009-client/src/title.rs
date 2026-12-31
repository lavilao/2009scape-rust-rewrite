//! Native main menu, preferences and account form. The scene is painted once per window size.
mod landscape;
use crate::app::{draw_centered, hit_rect, LoginState};
use crate::render::{pack, Font, Screen, BLACK, WHITE};
use crate::sprites::{SpriteCache, LOGO_NAME, TITLE_BG_GROUP};
use rs2009_protocol::options::Options;
use winit::keyboard::KeyCode;

const CREAM: u32 = pack(255, 235, 189);
const BRASS: u32 = pack(188, 143, 73);
const AMBER: u32 = pack(255, 195, 84);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Play,
    Create,
    Settings,
    Quit,
    Language,
    Music,
    Effects,
    Brightness,
    Window,
    Username,
    Password,
    Submit,
    Back,
}
use Action::*;
const MAIN: &[Action] = &[Play, Create, Settings, Quit];
const PREFS: &[Action] = &[Music, Effects, Brightness, Window, Language, Back];
const LOGIN: &[Action] = &[Username, Password, Submit, Back];
#[derive(Debug, Clone, Default)]
pub(crate) struct Menu {
    pub settings: bool,
    pub spanish: bool,
    pub selected: usize,
    pub options: Options,
    pub changed: u8,
}
impl Menu {
    pub fn choose<'a>(&self, en: &'a str, es: &'a str) -> &'a str {
        if self.spanish {
            es
        } else {
            en
        }
    }
    pub fn merge(&self, mut saved: Options) -> Options {
        if self.changed & 1 != 0 {
            saved.music = self.options.music;
        }
        if self.changed & 2 != 0 {
            saved.effects = self.options.effects;
        }
        if self.changed & 4 != 0 {
            saved.brightness = self.options.brightness;
        }
        if self.changed & 8 != 0 {
            saved.fixed = self.options.fixed;
        }
        saved
    }
}
impl LoginState {
    fn actions(&self) -> &'static [Action] {
        if self.form_open {
            LOGIN
        } else if self.menu.settings {
            PREFS
        } else {
            MAIN
        }
    }
    fn row(&self, w: usize, h: usize, index: usize) -> [i32; 4] {
        let cx = w as i32 / 2;
        let y = h as i32 / 2 - 114;
        if self.form_open {
            [cx - 126, y + [59, 127, 188, 233][index], 252, 36]
        } else if self.menu.settings {
            [cx - 126, y + 42 + index as i32 * 39, 252, 33]
        } else {
            [cx - 126, y + 45 + index as i32 * 52, 252, 43]
        }
    }
    pub fn hit(&self, w: usize, h: usize, mouse: (f32, f32)) -> Option<usize> {
        self.actions()
            .iter()
            .enumerate()
            .position(|(i, _)| hit_rect(self.row(w, h, i), mouse))
    }
    fn select(&mut self, index: usize) {
        self.menu.selected = index;
        if self.form_open {
            self.focus_password = index == 1;
        }
    }
    pub fn menu_click(&mut self, w: usize, h: usize, mouse: (f32, f32)) -> Option<Action> {
        let i = self.hit(w, h, mouse)?;
        self.select(i);
        let [x, _, width, _] = self.row(w, h, i);
        self.activate(if mouse.0 < (x + width / 2) as f32 {
            -1
        } else {
            1
        })
    }
    pub fn menu_key(&mut self, key: KeyCode, text: Option<&str>) -> Option<Action> {
        let n = self.actions().len();
        let i = self.menu.selected;
        match key {
            KeyCode::ArrowDown | KeyCode::Tab => self.select((i + 1) % n),
            KeyCode::ArrowUp => self.select((i + n - 1) % n),
            KeyCode::Escape if self.form_open || self.menu.settings => self.back(),
            KeyCode::Enter | KeyCode::NumpadEnter if self.form_open && i < 2 => {
                if i == 0 && !self.username.trim().is_empty() && !self.ready() {
                    self.select(1)
                } else {
                    return self.submit();
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter => return self.activate(1),
            KeyCode::ArrowLeft | KeyCode::ArrowRight
                if self.menu.settings && self.actions()[i] != Back =>
            {
                return self.activate(if key == KeyCode::ArrowLeft { -1 } else { 1 })
            }
            KeyCode::Backspace if self.form_open && i < 2 => self.backspace(),
            _ if self.form_open && i < 2 => {
                for ch in text.unwrap_or_default().chars().filter(|c| !c.is_control()) {
                    self.type_char(ch)
                }
            }
            _ => {}
        }
        None
    }
    fn submit(&mut self) -> Option<Action> {
        if self.ready() {
            Some(Submit)
        } else {
            self.status = self
                .menu
                .choose(
                    "Enter a username and password.",
                    "Escribe tu usuario y contraseña.",
                )
                .into();
            self.select(usize::from(!self.username.trim().is_empty()));
            None
        }
    }
    pub(crate) fn back(&mut self) {
        if self.form_open {
            self.password.clear();
        }
        self.form_open = false;
        self.new_user = false;
        self.focus_password = false;
        self.menu.settings = false;
        self.status.clear();
        self.select(0);
    }
    fn activate(&mut self, dir: i16) -> Option<Action> {
        let action = self.actions()[self.menu.selected];
        let change =
            |value: u8, step: i16, max: i16| (i16::from(value) + dir * step).clamp(0, max) as u8;
        let m = &mut self.menu;
        match action {
            Play | Create => {
                self.new_user = action == Create;
                if self.new_user {
                    self.username.clear();
                    self.password.clear();
                }
                self.status.clear();
                self.form_open = true;
                self.select(usize::from(!self.username.is_empty()));
            }
            Settings => {
                m.settings = true;
                self.select(0);
            }
            Quit => return Some(Quit),
            Submit => return self.submit(),
            Back => self.back(),
            Language => m.spanish = !m.spanish,
            Music => {
                m.options.music = change(m.options.music, 10, 100);
                m.changed |= 1;
            }
            Effects => {
                m.options.effects = change(m.options.effects, 10, 100);
                m.changed |= 2;
            }
            Brightness => {
                m.options.brightness = change(m.options.brightness, 1, 4);
                m.changed |= 4;
            }
            Window => {
                m.options.fixed = !m.options.fixed;
                m.changed |= 8;
            }
            Username | Password => {}
        }
        None
    }
}
fn backdrop(screen: &mut Screen, font: &mut Font, sprites: &mut SpriteCache) {
    let (cx, h) = (screen.width as i32 / 2, screen.height as i32);
    if let Some(bg) = sprites
        .pack_named("titlebg")
        .or_else(|| sprites.pack(TITLE_BG_GROUP))
    {
        let w = (h * 956 / 503).max(screen.width as i32);
        let bh = w * 503 / 956;
        sprites.blit_region(screen, &bg, 0, [cx - w / 2, (h - bh) / 2, w, bh], false);
    } else {
        landscape::paint(screen);
    }
    let y = (h / 2 - 203).max(8);
    if let Some(logo) = sprites
        .pack_named(LOGO_NAME)
        .filter(|l| !l.children.is_empty())
    {
        let c = &logo.children[0];
        let height = i32::from(c.height).clamp(1, 100);
        let width = i32::from(c.width) * height / i32::from(c.height).max(1);
        sprites.blit_region(
            screen,
            &logo,
            0,
            [cx - width / 2, h / 2 - 140 - height, width, height],
            false,
        );
    } else {
        for (dy, color) in [(4, BLACK), (2, pack(126, 68, 26)), (0, CREAM)] {
            draw_centered(screen, font, cx, y + dy, 46, color, "2009Scape");
        }
        let ly = y + 66;
        for dx in [-114, 16] {
            screen.fill_rect(cx + dx, ly, 98, 1, BRASS);
        }
        diamond(screen, cx, ly, 6, AMBER);
    }
}
fn diamond(s: &mut Screen, x: i32, y: i32, r: i32, c: u32) {
    for dy in -r..=r {
        let w = r - dy.abs();
        s.fill_rect(x - w, y + dy, 2 * w + 1, 1, c);
    }
}
fn frame(s: &mut Screen, [x, y, w, h]: [i32; 4], fill: u32, edge: u32) {
    s.fill_rect(x, y, w, h, fill);
    s.rect_outline(x, y, w, h, BLACK);
    s.rect_outline(x + 1, y + 1, w - 2, h - 2, edge);
    s.fill_rect(x + 2, y + 2, w - 4, 1, pack(130, 107, 83));
    s.fill_rect(x + 2, y + h - 4, w - 4, 2, pack(28, 22, 22));
}
pub(crate) fn draw(
    screen: &mut Screen,
    font: &mut Font,
    sprites: &mut SpriteCache,
    background: &mut Option<Screen>,
    login: &LoginState,
    connecting: bool,
    mouse: (f32, f32),
) {
    let (w, h) = (screen.width, screen.height);
    let cx = w as i32 / 2;
    let y = h as i32 / 2 - 114;
    if background
        .as_ref()
        .is_none_or(|s| s.width != w || s.height != h)
    {
        let mut s = Screen::new(w, h);
        backdrop(&mut s, font, sprites);
        *background = Some(s);
    }
    screen
        .buf
        .copy_from_slice(&background.as_ref().unwrap().buf);
    let m = &login.menu;
    let tr = |a, b| m.choose(a, b);
    let tall = login.form_open || m.settings;
    let ph = if tall { 302 } else { 274 };
    screen.blend_rect(cx - 157, y - 6, 314, ph + 6, BLACK, 110);
    frame(screen, [cx - 154, y - 10, 308, ph], pack(37, 32, 34), BRASS);
    screen.rect_outline(cx - 148, y - 4, 296, ph - 12, pack(101, 77, 49));
    for dx in [-147, 147] {
        for dy in [-3, ph - 18] {
            diamond(screen, cx + dx, y + dy, 3, AMBER);
        }
    }
    let heading = if m.settings {
        tr("Settings", "Ajustes")
    } else if login.form_open {
        if login.new_user {
            tr("Create account", "Crear cuenta")
        } else {
            tr("Log in", "Iniciar sesión")
        }
    } else {
        tr("Main menu", "Menú principal")
    };
    draw_centered(screen, font, cx, y + 7, 18, CREAM, heading);
    let hover = login.hit(w, h, mouse);
    for (i, &action) in login.actions().iter().enumerate() {
        let rect @ [x, by, bw, bh] = login.row(w, h, i);
        let selected = !connecting && m.selected == i;
        let hot = !connecting && hover == Some(i);
        let primary = matches!(action, Play | Submit);
        let (fill, edge) = if primary {
            (
                if hot {
                    pack(161, 88, 27)
                } else {
                    pack(122, 61, 21)
                },
                AMBER,
            )
        } else {
            (
                if hot || selected {
                    pack(83, 67, 57)
                } else {
                    pack(53, 47, 48)
                },
                if hot || selected {
                    AMBER
                } else {
                    pack(126, 100, 67)
                },
            )
        };
        frame(screen, rect, fill, edge);
        if selected {
            diamond(screen, x - 9, by + bh / 2, 4, AMBER);
            diamond(screen, x + bw + 8, by + bh / 2, 4, AMBER);
        }
        if matches!(action, Username | Password) {
            let (label, value) = if action == Username {
                (tr("Username", "Usuario"), login.username.clone())
            } else {
                (tr("Password", "Contraseña"), login.masked_password())
            };
            font.draw(screen, x, by - 22, 13, CREAM, false, label);
            screen.fill_rect(x + 3, by + 3, bw - 6, bh - 7, pack(22, 20, 23));
            let mut visible = value.as_str();
            while font.width(15, visible) > bw - 26 {
                visible = &visible[visible.chars().next().unwrap().len_utf8()..];
            }
            let len = font.draw(screen, x + 10, by + 8, 15, WHITE, false, visible);
            if selected {
                screen.fill_rect(x + 11 + len, by + 9, 1, 17, AMBER);
            }
            continue;
        }
        let mut label = match action {
            Play => tr("Play", "Jugar").into(),
            Create => tr("Create account", "Crear cuenta").into(),
            Settings => tr("Settings", "Ajustes").into(),
            Quit => tr("Quit", "Salir").into(),
            Back => tr("Back", "Volver").into(),
            Submit => if connecting {
                tr("Connecting...", "Conectando...")
            } else {
                heading
            }
            .into(),
            Music => format!("{}   {}%", tr("Music", "Música"), m.options.music),
            Effects => format!("{}   {}%", tr("Effects", "Efectos"), m.options.effects),
            Brightness => format!(
                "{}   {}/5",
                tr("Brightness", "Brillo"),
                m.options.brightness + 1
            ),
            Window => if m.options.fixed {
                tr("Fixed window", "Ventana fija")
            } else {
                tr("Resizable window", "Ventana ajustable")
            }
            .into(),
            Language => tr("Menu in English", "Menú en español").into(),
            _ => unreachable!(),
        };
        if m.settings && action != Back {
            label = format!("<    {label}    >");
        }
        let size = if primary { 18 } else { 15 };
        draw_centered(
            screen,
            font,
            cx,
            by + (bh - i32::from(size)) / 2 - 2,
            size,
            if selected || hot { WHITE } else { CREAM },
            &label,
        );
    }
    if !connecting && !login.status.is_empty() && !m.settings {
        let msg = font.fit_prefix(12, false, &login.status, 280);
        draw_centered(
            screen,
            font,
            cx,
            y + if login.form_open { 165 } else { ph + 5 },
            12,
            AMBER,
            msg,
        );
    }
    if h > 540 && (login.form_open || login.status.is_empty()) {
        draw_centered(
            screen,
            font,
            cx,
            y + ph + 6,
            12,
            CREAM,
            tr(
                "Arrows to select   ·   Enter to confirm   ·   Esc to go back",
                "Flechas para elegir   ·   Intro para confirmar   ·   Esc para volver",
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    #[test]
    fn prefilled_login_starts_on_menu_and_back_discards_credentials() {
        let mut l = LoginState {
            username: "ana".into(),
            password: "sample".into(),
            ..Default::default()
        };
        assert_eq!(l.actions(), MAIN);
        l.menu_key(ArrowDown, None);
        l.menu_key(ArrowDown, None);
        l.menu_key(Enter, None);
        l.menu_key(Escape, None);
        assert!(l.ready());
        assert_eq!(l.menu_key(Enter, None), None);
        assert!(l.form_open && l.focus_password && !l.new_user);
        assert_eq!(l.menu_key(Enter, None), Some(Submit));
        l.menu_key(Escape, None);
        assert!(l.password.is_empty() && !l.focus_password);
        assert_eq!(l.username, "ana");
        l.menu_key(ArrowUp, None);
        assert_eq!(l.menu_key(Enter, None), Some(Quit));
    }

    #[test]
    fn click_create_empty_validation_and_keyboard_entry() {
        let mut l = LoginState {
            username: "saved".into(),
            password: "old".into(),
            ..Default::default()
        };
        assert_eq!(l.menu_click(765, 503, (10., 10.)), None);
        assert_eq!(l.menu_click(765, 503, (382., 245.)), None);
        assert!(l.new_user && l.form_open && l.username.is_empty() && l.password.is_empty());
        l.menu_key(Enter, None);
        assert!(!l.status.is_empty() && !l.focus_password);
        l.menu_key(KeyA, Some("ana"));
        l.menu_key(Tab, None);
        l.menu_key(KeyX, Some("xñ"));
        assert_eq!(l.masked_password(), "**");
        l.menu_key(Backspace, None);
        assert_eq!(l.password, "x");
        assert_eq!(l.menu_click(765, 503, (382., 338.)), Some(Submit));
    }

    #[test]
    fn title_changes_only_override_edited_profile_fields() {
        let mut l = LoginState::default();
        l.menu_key(ArrowDown, None);
        l.menu_key(ArrowDown, None);
        l.menu_key(Enter, None);
        assert!(l.menu.settings);
        l.menu_key(ArrowLeft, None);
        for _ in 0..3 {
            l.menu_key(ArrowDown, None);
        }
        l.menu_key(Enter, None);
        l.menu_key(ArrowDown, None);
        l.menu_key(ArrowRight, None);
        l.menu_key(Escape, None);
        let saved = Options {
            music: 30,
            effects: 10,
            brightness: 4,
            one_button: true,
            ..Default::default()
        };
        assert_eq!(
            l.menu.merge(saved),
            Options {
                music: 60,
                fixed: true,
                ..saved
            }
        );
        assert!(l.menu.spanish && !l.menu.settings);
    }

    #[test]
    fn fallback_repaints_on_resize_and_never_draws_plaintext() {
        let mut l = LoginState::default();
        let mut font = Font::embedded();
        let mut sprites = SpriteCache::new(None);
        let mut background = None;
        l.menu_key(Enter, None);
        for (w, h) in [(1024, 768), (765, 503), (640, 480)] {
            let mut screen = Screen::new(w, h);
            let mut render = |l: &LoginState| {
                draw(
                    &mut screen,
                    &mut font,
                    &mut sprites,
                    &mut background,
                    l,
                    false,
                    (0., 0.),
                );
                screen.buf.clone()
            };
            l.password = "abcd".into();
            let first = render(&l);
            l.password = "1234".into();
            assert!(render(&l) == first);
            l.password.clear();
            assert!(render(&l) != first);
            assert_eq!(background.as_ref().unwrap().width, w);
            assert_eq!(l.hit(w, h, ((w / 2) as f32, (h / 2 + 28) as f32)), Some(1));
        }
    }
}
