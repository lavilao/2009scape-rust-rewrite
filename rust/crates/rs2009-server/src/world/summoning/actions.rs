use super::*;

const MENU: u8 = 0;
const INFUSE: u8 = 1;
const SCROLLS: u8 = 3;
const COMPANION: u8 = 5;

impl WorldState {
    fn summoning_menu(&mut self, name: &str, index: u16, page: u8) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let (title, line, options) = match page {
            MENU => (
                "Summoning obelisk",
                "Choose an action. First pet adoption costs 100 coins.".into(),
                vec![
                    "Infuse pouch".into(),
                    "Make ten scrolls".into(),
                    "Call cat".into(),
                    "Call dog".into(),
                ],
            ),
            INFUSE..=4 => {
                let start = usize::from((page - INFUSE) % 2) * 3;
                let mut options: Vec<String> = RECIPES[start..start + 3]
                    .iter()
                    .map(|r| format!("{} (level {})", r.kind.name, r.level))
                    .collect();
                options.push(if start == 0 { "More..." } else { "Back..." }.into());
                (
                    "Summoning obelisk",
                    if page < SCROLLS {
                        "Bring a pouch, charm, shards and a secondary ingredient."
                    } else {
                        "Each infused pouch makes ten matching scrolls."
                    }
                    .into(),
                    options,
                )
            }
            COMPANION => {
                let Some(f) = p.follower.as_ref().filter(|f| f.index == index) else {
                    return;
                };
                let verb = if matches!(f.kind, Kind::Pet(_)) {
                    "Feed"
                } else {
                    "Use special"
                };
                (
                    npc_label(f.npc).unwrap(),
                    status(p, self.tick_count),
                    vec![verb.into(), "Take cargo".into(), "Dismiss".into()],
                )
            }
            _ => return,
        };
        p.dialogue = Some((index, DIALOGUE, page));
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: index,
                name: title.into(),
                line,
                options,
            }),
        );
    }

    pub(in crate::world) fn summoning_choice(
        &mut self,
        name: &str,
        index: u16,
        page: u8,
        choice: u8,
    ) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        p.dialogue = None;
        if page == COMPANION {
            let Some(f) = p.follower.as_ref().filter(|f| f.index == index) else {
                return;
            };
            let action = match choice {
                0 if matches!(f.kind, Kind::Pet(_)) => "feed",
                0 => "special",
                1 => "take",
                2 => "dismiss",
                _ => return,
            };
            self.summon_command(name, Some(action), None);
            return;
        }
        let Some(&site) = SITES.get(usize::from(index)) else {
            return;
        };
        if p.position.plane != site.plane
            || chebyshev(&p.position, &site) > 1
            || !self
                .objects
                .iter()
                .any(|o| o.obj_id == OBELISK && o.position == site && o.ready())
        {
            self.message(name, "Move next to the obelisk.");
            return;
        }
        match (page, choice) {
            (MENU, 0) => self.summoning_menu(name, index, INFUSE),
            (MENU, 1) => self.summoning_menu(name, index, SCROLLS),
            (MENU, 2 | 3) => {
                self.summon_command(name, Some(if choice == 2 { "cat" } else { "dog" }), None)
            }
            (INFUSE..=4, 3) => {
                self.summoning_menu(name, index, if page % 2 == 1 { page + 1 } else { page - 1 })
            }
            (INFUSE..=4, 0..=2) => {
                let r = &RECIPES[usize::from((page - INFUSE) % 2 * 3 + choice)];
                self.infuse(name, r, page >= SCROLLS);
            }
            _ => {}
        }
    }

    fn infuse(&mut self, name: &str, r: &Recipe, scrolls: bool) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        if p.skills.levels()[SUMMONING] < r.level {
            self.message(name, &format!("You need level {} Summoning.", r.level));
            return;
        }
        let costs = [
            (POUCH, 1),
            (SHARDS, r.shards),
            (r.charm, 1),
            (r.ingredient, 1),
        ];
        let convert = [(r.kind.pouch, 1)];
        let (inputs, id, count, xp): (&[(u16, u32)], u16, u32, u16) = if scrolls {
            (&convert, r.kind.scroll, 10, r.scroll_xp)
        } else {
            (&costs, r.kind.pouch, 1, r.xp)
        };
        if inputs.iter().any(|&(item, n)| pack_count(p, item) < n) {
            let needed = inputs
                .iter()
                .map(|&(item, n)| {
                    format!(
                        "{} x {}",
                        n,
                        item_label(item).unwrap_or_else(|| self.item_defs.name(item))
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            self.message(name, &format!("You need {needed}."));
            return;
        }
        let original = p.inventory.clone();
        for &(item, n) in inputs {
            remove_items(p, item, n);
        }
        if pack_count(p, id).checked_add(count).is_none() || !p.add_item(id, count) {
            p.inventory = original;
            self.message(name, "Make room in your backpack first.");
            return;
        }
        self.award_xp(name, SUMMONING, f64::from(xp) / 10.0);
        self.send_item_panels(name);
        self.message(
            name,
            &format!("You make {count} x {}.", item_label(id).unwrap()),
        );
    }

    pub(in crate::world) fn summon_item(&mut self, name: &str, slot: u8) -> bool {
        let Some(id) = self
            .players
            .get(name)
            .and_then(|p| p.inventory.get(usize::from(slot)))
            .map(|s| s.id)
        else {
            return false;
        };
        let result = if (1555..=1560).contains(&id) {
            let result = self.summon_quest_kitten(name);
            if result.is_ok() {
                remove_items(self.players.get_mut(name).unwrap(), id, 1);
                self.send_item_panels(name);
            }
            result
        } else if let Some(r) = RECIPES.iter().find(|r| r.kind.pouch == id) {
            self.start_follower(name, Kind::Spirit(r))
        } else if scroll(id) {
            self.special(name, Some(id))
        } else {
            return false;
        };
        if let Err(reason) = result {
            self.message(name, reason);
        }
        true
    }

    pub(in crate::world) fn summon_command(
        &mut self,
        name: &str,
        action: Option<&str>,
        slot: Option<&str>,
    ) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let result = match action {
            Some("dismiss") => {
                self.dismiss_follower(name);
                return;
            }
            Some("cat") => self.start_follower(name, Kind::Pet(Species::Cat)),
            Some("dog") => self.start_follower(name, Kind::Pet(Species::Dog)),
            Some("special") => self.special(name, None),
            Some("feed") => match p.follower.as_ref().map(|f| f.kind) {
                Some(Kind::Pet(species)) => feed(p, species),
                _ => Err("Call a pet first."),
            },
            Some("store") => store(p, slot),
            Some("take") => {
                take(p);
                Ok(())
            }
            _ => {
                let msg = status(p, self.tick_count);
                self.message(name, &msg);
                return;
            }
        };
        if let Err(reason) = result {
            self.message(name, reason);
        } else if matches!(action, Some("feed" | "store" | "take")) {
            self.send_item_panels(name);
            self.message(name, &status(&self.players[name], self.tick_count));
        }
    }

    fn special(&mut self, name: &str, scroll_id: Option<u16>) -> Result<(), &'static str> {
        let p = self.players.get_mut(name).unwrap();
        let f = p.follower.as_ref().ok_or("Summon a familiar first.")?;
        let Kind::Spirit(r) = f.kind else {
            return Err("Pets cannot use scrolls.");
        };
        if scroll_id.is_some_and(|id| id != r.kind.scroll) || pack_count(p, r.kind.scroll) == 0 {
            return Err("You need a matching scroll.");
        }
        if self.tick_count < f.next_cast || f.energy < r.cost || f.strike.is_some() {
            return Err("Your familiar isn't ready yet.");
        }
        let mut strike = None;
        if r.kind.npc == BIRD.npc {
            if p.run_energy == 100 {
                return Err("You are already fully rested.");
            }
            p.run_energy = p
                .run_energy
                .saturating_add(p.skills.levels()[packets::skill_id::AGILITY].div_ceil(2))
                .min(100);
        } else if r.kind.npc == MOUND.npc {
            if !p.add_item(6032, 1) {
                return Err("Make room for compost first.");
            }
        } else {
            let n = self
                .npcs
                .iter_mut()
                .find(|n| {
                    Some(n.index) == p.combat_target
                        && n.alive()
                        && n.hp > 0
                        && n.position.plane == p.position.plane
                        && chebyshev(&p.position, &n.position) <= 2
                })
                .ok_or("Attack a nearby monster first.")?;
            if let Some(reason) = super::super::slayer::refusal(p, n.npc_id, &self.item_defs) {
                self.message(name, &reason);
                return Ok(());
            }
            if r.kind.npc == WOLF.npc {
                if n.target.as_deref().is_some_and(|target| target != name) {
                    return Err("That monster is fighting another player.");
                }

                let from = n.position;
                let next = Position {
                    x: from
                        .x
                        .saturating_add_signed(if from.x >= p.position.x { 1 } else { -1 }),
                    ..from
                };
                let map = self
                    .terrain
                    .as_ref()
                    .map_or(&OpenWorldMap as &dyn TileMap, |m| m);
                if movement::step_allowed(map, from, next) && chebyshev(&next, &n.spawn) <= 8 {
                    n.position = next;
                }
                n.target = None;
                n.wander_cooldown = 6;
                p.combat_target = None;
                let update = packets::encode_npc_update(&n.view());
                for tx in self.sessions.values() {
                    let _ = tx.send(update.clone());
                }
            } else {
                if !crate::conditions::in_multi_combat(p.position) {
                    return Err("Your familiar can only attack in multi-way combat.");
                }
                strike = Some(n.index);
            }
        }
        let f = p.follower.as_mut().unwrap();
        f.strike = strike;
        f.energy -= r.cost;
        f.next_cast = self.tick_count + 4;
        remove_items(p, r.kind.scroll, 1);
        let energy = p.run_energy;
        if r.kind.npc == BIRD.npc {
            self.send_to(name, &packets::encode_run_energy(energy));
        }
        self.send_item_panels(name);
        self.message(
            name,
            &format!(
                "Your {} uses {}.",
                r.kind.name,
                r.kind.scroll_name.trim_end_matches(" scroll")
            ),
        );
        Ok(())
    }
}

fn store(p: &mut Player, slot: Option<&str>) -> Result<(), &'static str> {
    let Some(Kind::Spirit(r)) = p.follower.as_ref().map(|f| f.kind) else {
        return Err("Summon a beast of burden first.");
    };
    if p.summoning.cargo.len() >= r.capacity {
        return Err("Your familiar cannot carry any more.");
    }
    let (index, item) = slot
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| p.inventory.get(i).map(|s| (i, *s)))
        .ok_or("Use ::summon store <slot 1-28>.")?;
    if Player::stackable(item.id) || item.amount != 1 {
        return Err("Only single, unstackable items can be stored.");
    }
    p.summoning.cargo.push(p.inventory.remove(index));
    Ok(())
}

fn status(p: &Player, now: u64) -> String {
    let cargo = p.summoning.cargo.len();
    let Some(f) = &p.follower else {
        return format!("No follower. {cargo} cargo. Use ::summon take, cat or dog. Infuse pouches at Taverley (2925, 3442).");
    };
    let label = npc_label(f.npc).unwrap();
    match f.kind {
        Kind::Pet(species) => {
            let pet = match species {
                Species::Cat => p.summoning.cat,
                Species::Dog => p.summoning.dog,
            }
            .unwrap();
            format!(
                "{label}: {}% grown, {}% hungry. Use ::summon feed.",
                pet.age.min(ADULT) * 100 / ADULT,
                u32::from(pet.hunger) * 100 / u32::from(STARVING)
            )
        }
        Kind::Spirit(r) if r.capacity == 0 => format!(
            "{label}: {} min, {} special points. Use a {}.",
            f.until.saturating_sub(now).div_ceil(MINUTE),
            f.energy,
            r.kind.scroll_name
        ),
        Kind::Spirit(r) => format!(
            "{label}: {} min, {} special points, {cargo}/{} carried. Use ::summon store <slot>.",
            f.until.saturating_sub(now).div_ceil(MINUTE),
            f.energy,
            r.capacity
        ),
    }
}

impl WorldState {
    pub(in crate::world) fn summoning_obelisk(
        &mut self,
        name: &str,
        id: u16,
        pos: Position,
    ) -> bool {
        if id != OBELISK {
            return false;
        }
        let Some(site) = SITES.iter().position(|s| *s == pos) else {
            return false;
        };
        if !self
            .players
            .get(name)
            .is_some_and(|p| p.position.plane == pos.plane && chebyshev(&p.position, &pos) <= 1)
        {
            self.message(name, "Move next to the obelisk.");
        } else {
            self.summoning_menu(name, site as u16, MENU);
        }
        true
    }
    pub(in crate::world) fn own_follower(&mut self, name: &str, index: u16) -> bool {
        if self
            .players
            .get(name)
            .and_then(|p| p.follower.as_ref())
            .is_some_and(|f| f.index == index)
        {
            self.summoning_menu(name, index, COMPANION);
            true
        } else {
            false
        }
    }
}
