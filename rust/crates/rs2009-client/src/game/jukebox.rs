//! Music catalog with local availability and reference unlock descriptions.
use super::{Font, GameState, Screen, BLACK, CYAN, GOLD, GRAY, GREEN, WHITE};
use crate::music_tracks::{area_track, track_metadata, TrackMetadata, JUKEBOX};
use rs2009_protocol::cache::DiskCache;
mod catalogue;
use std::collections::{BTreeMap, BTreeSet};
const ROW: i32 = 17;
const FIRST: i32 = 68;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Auto,
    Manual(u16),
    Stopped,
}
pub(crate) struct Panel {
    names: BTreeMap<u16, String>,
    unlocked: BTreeSet<u16>,
    pub(crate) mode: Mode,
    pub(crate) playing: Option<u16>,
    page: usize,
    show_all: bool,
    selected: Option<u16>,
}
impl Panel {
    pub(super) fn new(dir: Option<&std::path::Path>) -> Self {
        let mut names: BTreeMap<_, _> = JUKEBOX.iter().map(|&(id, n)| (id, n.to_owned())).collect();
        if let Some(cache) = dir.and_then(|d| DiskCache::open(d).ok()) {
            if let Ok(table) = cache.ref_table(6) {
                names.retain(|id, _| table.ids.binary_search(id).is_ok());
                for &id in &table.ids {
                    names.entry(id).or_insert_with(|| format!("Track {id}"));
                }
                if let Some(titles) = catalogue::titles(&cache) {
                    for (id, title) in titles {
                        if let Some(name) = names.get_mut(&id) {
                            *name = title;
                        }
                    }
                }
            }
        }
        Self {
            names,
            unlocked: [0, 62].into(),
            mode: Mode::Auto,
            playing: None,
            page: 0,
            show_all: false,
            selected: None,
        }
    }
    pub(super) fn sync(&mut self, ids: BTreeSet<u16>) {
        for &id in &ids {
            self.names
                .entry(id)
                .or_insert_with(|| format!("Track {id}"));
        }
        self.unlocked = ids;
        if self.selected.is_some_and(|id| self.unlocked.contains(&id)) {
            self.selected = None;
        }
        self.page = self.page.min(self.last());
    }
    fn selected_hint(&self) -> Option<&'static TrackMetadata> {
        track_metadata(self.selected?)
    }
    fn visible(&self) -> impl Iterator<Item = (&u16, &String)> {
        self.names
            .iter()
            .filter(|(id, _)| self.show_all || self.unlocked.contains(id))
    }
    fn last(&self) -> usize {
        self.visible().count().saturating_sub(1) / GameState::JUKEBOX_ROWS
    }
    fn turn(&mut self, prev: bool) {
        self.selected = None;
        self.page = if prev {
            self.page.saturating_sub(1)
        } else {
            (self.page + 1).min(self.last())
        };
    }
    fn press(&mut self, x: i32, y: i32) -> Option<Mode> {
        self.selected = None;
        if y < 26 && x >= 180 {
            self.show_all = !self.show_all;
            self.page = 0;
            return None;
        }
        if (26..47).contains(&y) {
            return match x {
                0..=70 => Some(Mode::Auto),
                71..=135 => Some(Mode::Stopped),
                _ => None,
            };
        }
        if y >= FIRST + ROW * GameState::JUKEBOX_ROWS as i32 {
            if x < 80 || x > 190 {
                self.turn(x < 80);
            }
            return None;
        }
        if y < FIRST {
            return None;
        }
        let i = self.page * GameState::JUKEBOX_ROWS + ((y - FIRST) / ROW) as usize;
        let (&id, _) = self.visible().nth(i)?;
        if self.unlocked.contains(&id) {
            Some(Mode::Manual(id))
        } else {
            self.selected = Some(id);
            None
        }
    }
    pub(crate) fn requested(&self, x: u16, y: u16) -> Option<u16> {
        match self.mode {
            Mode::Auto => Some(area_track(x, y)),
            Mode::Manual(id) => Some(id),
            Mode::Stopped => None,
        }
    }
}
impl GameState {
    pub(crate) fn music_input(
        &mut self,
        width: i32,
        mouse: (f32, f32),
        scroll: Option<bool>,
        right: bool,
    ) -> (bool, Option<Mode>) {
        let (x, y, w, h) = Self::music_rect(width);
        if !self.music_open || !crate::app::hit_rect([x, y, w, h], mouse) {
            return (false, None);
        }
        if let Some(up) = scroll {
            self.jukebox.turn(up);
            return (true, None);
        }
        let previous_selection = self.jukebox.selected;
        let mode = if right {
            None
        } else {
            self.jukebox.press(mouse.0 as i32 - x, mouse.1 as i32 - y)
        };
        if self.jukebox.selected != previous_selection {
            if let Some(entry) = self.jukebox.selected_hint() {
                self.push_chat(&format!("{} ({})", entry.name, entry.unlock_hint));
            }
        }
        (true, mode)
    }
    pub(super) fn draw_music(&self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::music_rect(screen.width as i32);
        let j = &self.jukebox;
        screen.blend_rect(x, y, w, h, BLACK, 236);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(
            screen,
            x + 10,
            y + 6,
            14,
            GOLD,
            true,
            &format!("Music   {} / {}", j.unlocked.len(), j.names.len()),
        );
        font.draw(
            screen,
            x + 184,
            y + 6,
            12,
            CYAN,
            true,
            if j.show_all { "Unlocked" } else { "Show all" },
        );
        font.draw(
            screen,
            x + 10,
            y + 27,
            13,
            if j.mode == Mode::Auto { GREEN } else { CYAN },
            true,
            "Auto",
        );
        font.draw(
            screen,
            x + 80,
            y + 27,
            13,
            if j.mode == Mode::Stopped { GREEN } else { CYAN },
            true,
            "Stop",
        );
        if matches!(j.mode, Mode::Manual(_)) {
            font.draw(screen, x + 183, y + 27, 13, GREEN, true, "Manual");
        }
        let now = if let Some(entry) = j.selected_hint() {
            format!("Locked ({})", entry.unlock_hint)
        } else {
            match j.playing {
                Some(id) => format!(
                    "Playing   {}",
                    j.names.get(&id).map_or("Track", String::as_str)
                ),
                None if j.mode == Mode::Stopped => "Stopped".into(),
                None => "Audio unavailable".into(),
            }
        };
        let fit = font.fit_prefix(12, false, &now, w - 20);
        font.draw(screen, x + 10, y + 47, 12, WHITE, false, fit);
        for (i, (&id, name)) in j
            .visible()
            .skip(j.page * Self::JUKEBOX_ROWS)
            .take(Self::JUKEBOX_ROWS)
            .enumerate()
        {
            let ry = y + FIRST + i as i32 * ROW;
            let playing = j.playing == Some(id);
            let open = j.unlocked.contains(&id);
            if playing {
                screen.blend_rect(x + 4, ry, w - 8, ROW, GREEN, 35);
            }
            let fit = font.fit_prefix(12, false, name, w - 74);
            font.draw(
                screen,
                x + 12,
                ry + 1,
                12,
                if playing {
                    GREEN
                } else if open {
                    WHITE
                } else {
                    GRAY
                },
                false,
                fit,
            );
            font.draw(
                screen,
                x + w - 51,
                ry + 1,
                11,
                if open { CYAN } else { GRAY },
                false,
                if open { "Play" } else { "Locked" },
            );
        }
        font.draw(screen, x + 10, y + h - 21, 12, CYAN, true, "< Prev");
        font.draw(
            screen,
            x + 109,
            y + h - 21,
            12,
            GOLD,
            true,
            &format!("{} / {}", j.page + 1, j.last() + 1),
        );
        font.draw(screen, x + w - 54, y + h - 21, 12, CYAN, true, "Next >");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browse_unlocked_and_locked_rows_and_override_area_changes() {
        let mut j = Panel::new(None);
        j.sync([0, 62, 815].into());
        assert_eq!(j.press(22, FIRST + ROW * 2), Some(Mode::Manual(815)));
        j.mode = Mode::Manual(815);
        assert_eq!(j.requested(3280, 3200), Some(815));
        j.mode = j.press(30, 30).unwrap();
        assert_eq!(j.requested(3280, 3200), Some(36));
        j.mode = j.press(90, 30).unwrap();
        assert_eq!(j.requested(3222, 3218), None);
        j.press(205, 10);
        assert_eq!(j.press(32, FIRST + ROW), None);
        j.sync((0..668).collect());
        for _ in 0..100 {
            j.turn(false);
        }
        assert_eq!(j.page, 51);
        assert_eq!(j.press(20, FIRST + 4 * ROW), Some(Mode::Manual(667)));
    }

    #[test]
    fn locked_selection_shows_reference_hint_without_requesting_playback() {
        let mut panel = Panel::new(None);
        panel.sync([0, 62].into());
        panel.press(205, 10);
        assert_eq!(panel.press(32, FIRST + ROW), None);
        let hint = panel.selected_hint().unwrap();
        assert_eq!(hint.id, 1);
        assert_eq!(hint.name, "Iban");
        assert_eq!(hint.unlock_hint, "at Iban's lair in the Underground Pass.");
        assert_eq!(panel.mode, Mode::Auto);
        panel.sync([0, 1, 62].into());
        assert!(panel.selected_hint().is_none());
        assert_eq!(panel.press(32, FIRST + ROW), Some(Mode::Manual(1)));
    }

    #[test]
    fn music_unlock_snapshots_preserve_manual_selection_and_stop_mode() {
        let mut panel = Panel::new(None);
        panel.mode = Mode::Manual(62);
        panel.playing = Some(62);
        let ids = [0, 62, 216, 250, 454, 533, 534, 535, 541, 565, 600, 602].into();
        panel.sync(ids);
        assert_eq!(panel.mode, Mode::Manual(62));
        assert_eq!(panel.playing, Some(62));
        assert_eq!(panel.requested(3364, 9627), Some(62));
        assert_eq!(panel.requested(3280, 3200), Some(62));

        panel.mode = Mode::Stopped;
        panel.sync(panel.unlocked.clone());
        assert_eq!(panel.mode, Mode::Stopped);
        assert_eq!(panel.requested(3364, 9627), None);
    }
}
