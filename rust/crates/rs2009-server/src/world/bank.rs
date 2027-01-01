//! Offline bank, indexed by the server's absolute slot numbers even when filtered.
use super::{free_space_for, pack_count, ItemStack, Player, Position, WorldState};
use rs2009_protocol::{
    bank::{self, Control, Status},
    item::ItemDef,
    packets::{self, bank_action::*},
    DiskCache,
};
use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};
const DAY: u64 = 86400;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Default)]
pub(super) struct Notes {
    base: HashMap<u16, u16>,
    note: HashMap<u16, u16>,
}
impl Notes {
    fn pair(&mut self, base: u16, note: u16) {
        self.base.insert(note, base);
        self.note.insert(base, note);
    }
    pub(super) fn fallback() -> Self {
        // In the bundled config certificates are adjacent to the original,
        // have the same name and omit the physical item's weight and examine.
        static FALLBACK: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
        let ids = FALLBACK.get_or_init(|| {
            let rows: Vec<serde_json::Value> =
                serde_json::from_str(include_str!("../../../../game/data/item_configs.json"))
                    .unwrap();
            rows.windows(2)
                .filter_map(|p| {
                    let id = p[0]["id"].as_str()?.parse::<u16>().ok()?;
                    let next = p[1]["id"].as_str()?.parse::<u16>().ok()?;
                    (id.checked_add(1) == Some(next)
                        && p[0]["name"].is_string()
                        && p[0]["name"] == p[1]["name"]
                        && p[0]["tradeable"] == "true"
                        && p[0]["examine"].is_string()
                        && p[1]["examine"].is_null()
                        && p[1]["weight"].is_null())
                    .then_some(id)
                })
                .collect()
        });
        let mut notes = Self::default();
        for &id in ids {
            notes.pair(id, id + 1);
        }
        notes
    }
}
pub(super) fn boxes() -> impl Iterator<Item = (u16, Position)> {
    [(3045, 3235), (3181, 3434), (3269, 3168), (3094, 3491)]
        .into_iter()
        .map(|(x, y)| (9398, Position { x, y, plane: 0 }))
}
fn protected(p: &Player) -> bool {
    p.bank_settings.pin_hash.is_some() && !p.bank_unlocked
}
fn expire(p: &mut Player, time: u64) {
    let b = &mut p.bank_settings;
    if b.delete_after.is_some_and(|end| end <= time) {
        b.pin_hash = None;
        b.delete_after = None;
        b.retry_after = 0;
    }
}
fn tab_exists(p: &Player, n: u8) -> bool {
    n == 0 || (n <= 9 && !p.bank_settings.tabs[n as usize - 1].is_empty())
}
fn deposit(p: &mut Player, notes: &Notes, slot: usize, all: bool) -> bool {
    let Some(s) = p.inventory.get(slot).copied() else {
        return false;
    };
    let id = notes.base.get(&s.id).copied().unwrap_or(s.id);
    let amount = if all { s.amount } else { s.amount.min(1) };
    if amount == 0 {
        return false;
    }
    if let Some(row) = p.bank.iter_mut().find(|row| row.id == id) {
        let Some(total) = row.amount.checked_add(amount) else {
            return false;
        };
        row.amount = total;
    } else {
        if p.bank.len() >= packets::BANK_CAPACITY {
            return false;
        }
        p.bank.push(ItemStack { id, amount });
        if p.bank_tab != 0 {
            p.bank_settings.assigned.insert(id, p.bank_tab);
        }
    }
    p.inventory[slot].amount -= amount;
    if p.inventory[slot].amount == 0 {
        p.inventory.remove(slot);
    }
    true
}
fn withdraw(p: &mut Player, notes: &Notes, slot: usize, all: bool) -> bool {
    let Some(s) = p.bank.get(slot).copied() else {
        return false;
    };
    let note = p
        .bank_settings
        .noted
        .then(|| notes.note.get(&s.id).copied())
        .flatten();
    let id = note.unwrap_or(s.id);
    let stackable = note.is_some() || Player::stackable(id);
    let desired = if all { s.amount } else { s.amount.min(1) };
    if desired == 0 {
        return false;
    }
    let amount = if stackable {
        let amount = desired.min(u32::MAX - pack_count(p, id));
        if amount == 0 {
            return false;
        }
        if let Some(stack) = p.inventory.iter_mut().find(|s| s.id == id) {
            stack.amount += amount;
        } else if !p.add_item(id, amount) {
            return false;
        }
        amount
    } else {
        let amount = desired.min(free_space_for(p, id));
        if amount == 0 {
            return false;
        }
        for _ in 0..amount {
            p.add_item(id, 1);
        }
        amount
    };
    p.bank[slot].amount -= amount;
    if p.bank[slot].amount == 0 && !(p.bank_settings.insert || p.bank_settings.placeholders) {
        p.bank.remove(slot);
        if !p.bank.iter().any(|r| r.id == id || r.id == s.id) {
            p.bank_settings.assigned.remove(&s.id);
        }
    }
    true
}
impl WorldState {
    pub(crate) fn load_notes(&mut self, cache: &DiskCache) {
        let Ok(table) = cache.ref_table(19) else {
            return;
        };
        let mut notes = Notes::default();
        for &group in &table.ids {
            let Ok(files) = cache.group_files(19, group) else {
                continue;
            };
            for (file, raw) in files {
                let Some(def) = ItemDef::decode(&raw) else {
                    continue;
                };
                if let (Some(base), Some(_)) = (def.certificate, def.certificate_template) {
                    notes.pair(base, group << 8 | file);
                }
            }
        }
        if !notes.base.is_empty() {
            self.bank_notes = notes;
        }
    }
    pub(super) fn bank_login(&mut self, name: &str) {
        let p = self.players.get_mut(name).unwrap();
        expire(p, now());
        if protected(p) {
            self.send_bank_panel(name);
            self.send_to(name, &[packets::OPCODE_OPEN_BANK]);
        }
    }
    pub fn send_bank_panel(&self, name: &str) {
        let Some(p) = self.players.get(name) else {
            return;
        };
        let b = &p.bank_settings;
        let locked = protected(p);
        let status = if locked {
            Status {
                locked: true,
                deletion_days: b
                    .delete_after
                    .map(|end| end.saturating_sub(now()).div_ceil(DAY)),
                protected: true,
                ..Default::default()
            }
        } else {
            Status {
                tabs: b.tabs.clone(),
                selected: p.bank_tab,
                assigned: p
                    .bank
                    .iter()
                    .map(|s| b.assigned.get(&s.id).copied().unwrap_or(0))
                    .collect(),
                insert: b.insert,
                placeholders: b.placeholders,
                noted: b.noted,
                deposit_only: p.deposit_only,
                locked,
                protected: b.pin_hash.is_some(),
                deletion_days: b
                    .delete_after
                    .map(|end| end.saturating_sub(now()).div_ceil(DAY)),
            }
        };
        self.send_to(name, &bank::frame(bank::STATUS, &status));
        if !locked && !p.deposit_only {
            self.send_to(
                name,
                &packets::encode_bank(&Self::bank_views(p, &self.item_defs)),
            );
        }
    }
    pub fn bank_action(&mut self, name: &str, slot: u8, action: u8) -> bool {
        self.golem_cleanup(name);
        self.tribal_cleanup(name);
        if self
            .players
            .get(name)
            .is_some_and(|p| p.tears_session.is_some())
        {
            return false;
        }

        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        expire(p, now());
        if protected(p) {
            self.send_bank_panel(name);
            return false;
        }
        let moved = match action {
            DEPOSIT_ONE | DEPOSIT_ALL => {
                deposit(p, &self.bank_notes, slot.into(), action == DEPOSIT_ALL)
            }
            WITHDRAW_ONE | WITHDRAW_ALL if !p.deposit_only => {
                withdraw(p, &self.bank_notes, slot.into(), action == WITHDRAW_ALL)
            }
            _ => false,
        };
        if moved {
            self.send_item_panels(name);
        } else {
            self.message(name, "No items moved. Check the slot and available space.");
        }
        self.send_bank_panel(name);
        moved
    }
    pub fn bank_control(&mut self, name: &str, action: Control) {
        if self
            .players
            .get(name)
            .is_some_and(|p| p.tears_session.is_some())
        {
            return;
        }

        if !self.players.contains_key(name) {
            return;
        }
        if let Err(message) = self.change_bank(name, action, now()) {
            self.message(name, message);
        }
        self.send_bank_panel(name);
    }
    fn change_bank(&mut self, name: &str, action: Control, time: u64) -> Result<(), &'static str> {
        let p = self.players.get_mut(name).unwrap();
        expire(p, time);
        if protected(p) && !matches!(action, Control::Unlock(_) | Control::DeletePin) {
            return Err("Enter your bank PIN first.");
        }
        let b = &mut p.bank_settings;
        match action {
            Control::SetPin(pin) if b.pin_hash.is_none() => {
                if pin.len() != 4 || !pin.bytes().all(|c| c.is_ascii_digit()) {
                    return Err("Choose four digits.");
                }
                b.pin_hash = Some(
                    rs2009_db::accounts::hash_password(&pin).map_err(|_| "PIN setup failed.")?,
                );
                p.bank_unlocked = true;
            }
            Control::Unlock(pin) if b.pin_hash.is_some() => {
                if time < b.retry_after {
                    return Err("Wait before trying your PIN again.");
                }
                if pin.len() != 4 || !b.matches_pin(&pin) {
                    b.retry_after = time + 10;
                    return Err("Incorrect PIN. Wait 10 seconds.");
                }
                b.retry_after = 0;
                p.bank_unlocked = true;
            }
            Control::DeletePin if b.pin_hash.is_some() => {
                b.delete_after.get_or_insert(time + 7 * DAY);
            }
            Control::KeepPin => b.delete_after = None,
            Control::Select(n) => {
                if !tab_exists(p, n) {
                    return Err("Create that tab first.");
                }
                p.bank_tab = n;
            }
            Control::Rename(n, label) if (1..=9).contains(&n) => {
                let label = label.trim();
                if label.len() > 12 || label.chars().any(char::is_control) {
                    return Err("Use up to twelve characters.");
                }
                b.tabs[n as usize - 1] = label.into();
                if label.is_empty() {
                    b.assigned.retain(|_, v| *v != n);
                    if p.bank_tab == n {
                        p.bank_tab = 0;
                    }
                } else {
                    p.bank_tab = n;
                }
            }
            Control::Assign(slot, n) => {
                if !tab_exists(p, n) {
                    return Err("Create that tab first.");
                }
                let item = p.bank.get(slot as usize).ok_or("Invalid bank slot.")?.id;
                if n == 0 {
                    p.bank_settings.assigned.remove(&item);
                } else {
                    p.bank_settings.assigned.insert(item, n);
                }
            }
            Control::Move(from, to)
                if (from as usize) < p.bank.len() && (to as usize) < p.bank.len() =>
            {
                if b.insert {
                    let moved = p.bank.remove(from as usize);
                    p.bank.insert(to as usize, moved);
                } else {
                    p.bank.swap(from as usize, to as usize);
                }
            }
            Control::Release(slot) if p.bank.get(slot as usize).is_some_and(|s| s.amount == 0) => {
                let row = p.bank.remove(slot as usize);
                if !p.bank.iter().any(|r| r.id == row.id) {
                    b.assigned.remove(&row.id);
                }
            }
            Control::Insert => b.insert = !b.insert,
            Control::Placeholders => b.placeholders = !b.placeholders,
            Control::Notes => b.noted = !b.noted,
            Control::DepositBox => p.deposit_only = true,
            Control::DepositPack => {
                for i in (0..p.inventory.len()).rev() {
                    deposit(p, &self.bank_notes, i, true);
                }
                self.send_item_panels(name);
            }
            _ => return Err("Invalid bank action."),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> WorldState {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player("saver", "pw").unwrap();
        w.players.get_mut("saver").unwrap().inventory = vec![
            ItemStack {
                id: 1511,
                amount: 5,
            },
            ItemStack { id: 436, amount: 3 },
            ItemStack {
                id: 995,
                amount: 100,
            },
        ];
        w
    }
    #[test]
    fn bank_tabs_notes_insert_swap_box_and_relogin() {
        let mut w = sample();
        let n = "saver";
        w.bank_control(n, Control::Rename(9, "Wood".into()));
        assert!(w.bank_action(n, 0, DEPOSIT_ALL));
        w.bank_control(n, Control::Select(0));
        assert!(w.bank_action(n, 0, DEPOSIT_ALL));
        assert!(w.bank_action(n, 0, DEPOSIT_ALL));
        w.bank_control(n, Control::Move(0, 2));
        assert_eq!(w.players[n].bank[0].id, 995);
        w.bank_control(n, Control::Insert);
        w.bank_control(n, Control::Move(2, 0));
        assert_eq!(w.players[n].bank[1].id, 995);
        w.bank_control(n, Control::Notes);
        assert!(w.bank_action(n, 0, WITHDRAW_ALL));
        assert_eq!(pack_count(&w.players[n], 1512), 5);
        assert_eq!(w.players[n].bank[0].amount, 0);
        w.logout_player(n).unwrap();
        w.login_player(n, "pw").unwrap();
        let p = &w.players[n];
        assert_eq!(p.bank_settings.tabs[8], "Wood");
        assert_eq!(p.bank_settings.assigned[&1511], 9);
        assert!(p.bank_settings.noted && p.bank_settings.insert);
        let pos = boxes().next().unwrap().1;
        w.players.get_mut(n).unwrap().position = pos;
        assert!(w.object_action(n, pos.x, pos.y));
        assert!(w.players[n].deposit_only);
        assert!(!w.bank_action(n, 1, WITHDRAW_ALL));
        w.bank_control(n, Control::DepositPack);
        assert_eq!(
            w.players[n].bank[0],
            ItemStack {
                id: 1511,
                amount: 5
            }
        );
        assert!(w.players[n].inventory.is_empty());
        w.chat(n, "::bank");
        w.bank_control(n, Control::Rename(9, String::new()));
        assert!(w.players[n].bank_settings.assigned.is_empty());
        assert!(w.bank_action(n, 0, WITHDRAW_ALL));
        w.bank_control(n, Control::Release(0));
        assert_eq!(w.players[n].bank.len(), 2);
    }
    #[test]
    fn bank_pin_protects_login_and_survives_until_seven_days() {
        let mut w = sample();
        let n = "saver";
        let time = now();
        assert!(w.bank_action(n, 0, DEPOSIT_ALL));
        w.change_bank(n, Control::SetPin("0123".into()), time)
            .unwrap();
        w.logout_player(n).unwrap();
        w.login_player(n, "pw").unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        w.attach_session(n, tx);
        let f = rx.try_recv().unwrap();
        assert_eq!(f[0], bank::STATUS);
        assert!(serde_json::from_slice::<Status>(&f[1..]).unwrap().locked);
        assert_eq!(rx.try_recv().unwrap(), [packets::OPCODE_OPEN_BANK]);
        assert!(rx.try_recv().is_err());
        assert!(!w.bank_action(n, 0, WITHDRAW_ALL));
        assert!(!w.bank_action(n, 0, DEPOSIT_ONE));
        assert!(w
            .change_bank(n, Control::Unlock("0000".into()), time)
            .is_err());
        assert!(w
            .change_bank(n, Control::Unlock("0123".into()), time + 1)
            .is_err());
        w.change_bank(n, Control::Unlock("0123".into()), time + 10)
            .unwrap();
        assert!(w.bank_action(n, 0, WITHDRAW_ALL));
        w.change_bank(n, Control::DeletePin, time + 11).unwrap();
        w.change_bank(n, Control::KeepPin, time + 12).unwrap();
        assert!(w.players[n].bank_settings.delete_after.is_none());
        w.change_bank(n, Control::DeletePin, time + 13).unwrap();
        w.logout_player(n).unwrap();
        w.login_player(n, "pw").unwrap();
        let p = w.players.get_mut(n).unwrap();
        expire(p, time + 7 * DAY + 12);
        assert!(protected(p));
        expire(p, time + 7 * DAY + 13);
        assert!(!protected(p));
    }
    #[test]
    fn bank_full_pack_merges_existing_stack_and_keeps_excess() {
        let mut w = sample();
        let n = "saver";
        let p = w.players.get_mut(n).unwrap();
        p.inventory.resize(28, ItemStack { id: 123, amount: 1 });
        p.bank = vec![
            ItemStack {
                id: 995,
                amount: 10,
            },
            ItemStack { id: 436, amount: 5 },
        ];
        assert!(w.bank_action(n, 0, WITHDRAW_ALL));
        assert_eq!(pack_count(&w.players[n], 995), 110);
        assert!(!w.bank_action(n, 0, WITHDRAW_ALL));
        assert_eq!(w.players[n].bank[0].amount, 5);
        assert!(!w.bank_action(n, 0, 255));
    }
}
