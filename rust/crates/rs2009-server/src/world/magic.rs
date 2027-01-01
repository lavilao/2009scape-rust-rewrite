//! Server-side spell costs, eligibility, item transformations and timed effects.
use super::{chebyshev, remove_items, ItemDefs, LiveNpc, Player, Position, WorldState};
use crate::quests::{quest_id as q, STAGE_COMPLETE};
use rs2009_protocol::{
    magic::{Effect, Impact, Spell, ANCIENT, BOOKS, LUNAR, OPCODE_BOOK, SPELLS, STANDARD},
    packets::skill_id,
};
use std::collections::HashMap;

type Result<T> = std::result::Result<T, &'static str>;

// Only offer the six interactions at the named obelisks and altars. Cache
// users can also trigger the interaction at the real location in the map.
pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    [
        (2151, 2841, 3425),
        (2152, 3087, 3570),
        (2153, 2625, 9831),
        (29415, 3087, 9931),
        (6552, 3233, 9315),
        (17010, 2157, 3863),
    ]
    .into_iter()
    .map(|(id, x, y)| (id, Position { x, y, plane: 0 }))
}

fn nearby(w: &WorldState, p: &Player, object: u16) -> bool {
    w.objects.iter().any(|obj| {
        obj.obj_id == object
            && obj.position.plane == p.position.plane
            && chebyshev(&p.position, &obj.position) <= 2
    }) || w.terrain.as_ref().is_some_and(|map| {
        let pos = p.position;
        (pos.x.saturating_sub(2)..=pos.x.saturating_add(2)).any(|x| {
            (pos.y.saturating_sub(2)..=pos.y.saturating_add(2))
                .any(|y| map.loc_at(x, y, pos.plane, object).is_some())
        })
    })
}

fn available(p: &Player, id: u16) -> u32 {
    p.inventory
        .iter()
        .filter(|s| s.id == id)
        .fold(0u32, |n, s| n.saturating_add(s.amount))
}
fn take(p: &mut Player, id: u16, n: u32) -> Result<()> {
    if available(p, id) < n {
        return Err("You don't have the required items.");
    }
    remove_items(p, id, n);
    Ok(())
}
fn give(p: &mut Player, id: u16, n: u32) -> Result<()> {
    if available(p, id).checked_add(n).is_none() || !p.add_item(id, n) {
        return Err("You don't have room for the result.");
    }
    Ok(())
}
fn supplied(p: &Player, rune: u16) -> bool {
    p.equipment.iter().any(|s| match rune {
        554 => matches!(s.id, 1387 | 1393 | 1401 | 3053..=3056 | 11736 | 11738),
        555 => matches!(s.id, 1383 | 1395 | 1403 | 6562 | 6563 | 11736 | 11738),
        556 => matches!(s.id, 1381 | 1397 | 1405),
        557 => matches!(s.id, 1385 | 1399 | 1407 | 3053..=3056 | 6562 | 6563),
        _ => false,
    })
}
fn check(p: &Player, spell: Spell) -> Result<()> {
    if p.spellbook != spell.book {
        return Err("You don't have that spellbook active.");
    }
    if p.skills.levels()[skill_id::MAGIC] < spell.level {
        return Err("Your Magic level is too low to cast this spell.");
    }
    if !spell
        .runes
        .iter()
        .all(|&(id, n)| supplied(p, id) || available(p, id) >= n)
    {
        return Err("You don't have enough runes for that spell.");
    }
    Ok(())
}
fn pay(p: &mut Player, spell: Spell) -> Result<()> {
    check(p, spell)?;
    for &(id, n) in spell.runes {
        if !supplied(p, id) {
            remove_items(p, id, n);
        }
    }
    Ok(())
}

fn enchant(tier: u8, item: u16) -> Result<u16> {
    const JEWELLERY: [[(u16, u16); 4]; 6] = [
        [(1637, 2550), (1656, 3853), (1694, 1727), (11072, 11074)],
        [(1639, 2552), (1658, 5521), (1696, 1729), (11076, 11079)],
        [(1641, 2568), (1660, 11194), (1698, 1725), (11085, 11088)],
        [(1643, 2570), (1662, 11090), (1700, 1731), (11092, 11095)],
        [(1645, 2572), (1664, 11113), (1702, 1704), (11115, 11126)],
        [(6575, 6583), (6577, 11128), (6581, 6585), (11130, 11133)],
    ];
    JEWELLERY[usize::from(tier) - 1]
        .iter()
        .find_map(|&(src, dst)| (src == item).then_some(dst))
        .ok_or("Choose a matching piece of unenchanted jewellery.")
}

fn superheat(p: &mut Player, item: u16) -> Result<f64> {
    // Prefer the highest alloy with all ingredients, including coal as target.
    for (ore, second, count, bar, level, xp) in [
        (451, 453, 8, 2363, 85, 50.0),
        (449, 453, 6, 2361, 70, 37.5),
        (447, 453, 4, 2359, 50, 30.0),
        (444, 0, 0, 2357, 40, 22.5),
        (440, 453, 2, 2353, 30, 17.5),
        (442, 0, 0, 2355, 20, 13.7),
        (440, 0, 0, 2351, 15, 12.5),
        (436, 438, 1, 2349, 1, 6.2),
    ] {
        if (item != ore && item != second) || available(p, ore) < 1 || available(p, second) < count
        {
            continue;
        }
        if p.skills.levels()[skill_id::SMITHING] < level {
            return Err("Your Smithing level is too low to make this bar.");
        }
        take(p, ore, 1)?;
        take(p, second, count)?;
        give(p, bar, 1)?;
        return Ok(super::adventures::family_crest::supplies::gold_xp(
            p, bar, xp,
        ));
    }
    Err("Select ore and carry all the ingredients for a bar.")
}

/// Changes that can fail are applied against a restorable inventory snapshot.
/// No XP, equipment effects or world mutation are committed until they pass.
fn transform(
    p: &mut Player,
    defs: &ItemDefs,
    effect: Effect,
    item: u16,
) -> Result<Option<(usize, f64)>> {
    use Effect::*;
    match effect {
        Alchemy(high) => {
            let coins = defs
                .alchemy_value(item, high)
                .ok_or("That item can't be turned into gold.")?;
            take(p, item, 1)?;
            give(p, 995, coins)?;
        }
        Superheat => return Ok(Some((skill_id::SMITHING, superheat(p, item)?))),
        Enchant(tier) => {
            let result = enchant(tier, item)?;
            take(p, item, 1)?;
            give(p, result, 1)?;
        }
        Orb(_, result) => {
            take(p, 567, 1)?;
            give(p, result, 1)?;
        }
        Humidify => {
            let mut changed = false;
            for s in &mut p.inventory {
                s.id = match s.id {
                    229 => 227,
                    1825 | 1827 | 1829 | 1831 => 1823,
                    1925 => 1929,
                    1923 => 1921,
                    1935 => 1937,
                    5331 | 5333..=5339 => 5340,
                    6667 => 6668,
                    7688 => 7690,
                    731 => 732,
                    1980 => 4458,
                    _ => continue,
                };
                changed = true;
            }
            if !changed {
                return Err("You have no containers to fill.");
            }
        }
        Cure => {
            if p.poison_severity == 0 {
                return Err("You aren't poisoned.");
            }
            p.poison_severity = 0;
            p.poison_ticks = 0;
        }
        HunterKit => give(p, 11159, 1)?,
        StringAmulet => {
            let result = match item {
                1673 | 1675 | 1677 | 1679 | 1681 | 1683 => item + 19,
                6579 => 6581,
                4082 => 4081,
                1714 => 1716,
                1720 => 1722,
                _ => return Err("Choose an unstrung amulet."),
            };
            take(p, item, 1)?;
            give(p, result, 1)?;
            return Ok(Some((skill_id::CRAFTING, 4.0)));
        }
        Plank => {
            let (dst, coins) = match item {
                1511 => (960, 70),
                1521 => (8778, 175),
                6333 => (8780, 350),
                6332 => (8782, 1050),
                _ => return Err("Choose suitable logs."),
            };
            take(p, item, 1)?;
            take(p, 995, coins)?;
            give(p, dst, 1)?;
        }
        BakePie => {
            let (dst, lvl, xp) = match item {
                2317 => (2323, 30, 130.0),
                2319 => (2327, 20, 110.0),
                2321 => (2325, 10, 78.0),
                7168 => (7170, 29, 128.0),
                7176 => (7178, 34, 138.0),
                7186 => (7188, 47, 164.0),
                7196 => (7198, 70, 210.0),
                7206 => (7208, 85, 240.0),
                7216 => (7218, 95, 260.0),
                _ => return Err("Choose an uncooked pie."),
            };
            if p.skills.levels()[skill_id::COOKING] < lvl {
                return Err("You need a higher Cooking level.");
            }
            take(p, item, 1)?;
            give(p, dst, 1)?;
            return Ok(Some((skill_id::COOKING, xp)));
        }
        Superglass => {
            let mut count = 0;
            for soda in [1781, 401, 10978] {
                let n = available(p, 1783).min(available(p, soda));
                if n == 0 {
                    continue;
                }
                if n > 28 {
                    return Err("Too much material.");
                }
                take(p, 1783, n)?;
                take(p, soda, n)?;
                for _ in 0..n {
                    give(p, 1775, 1)?;
                }
                count += n;
            }
            if count == 0 {
                return Err("Carry a bucket of sand and seaweed or soda ash.");
            }
            return Ok(Some((skill_id::CRAFTING, f64::from(count) * 10.0)));
        }
        Farming(_) | Teleport(..) => (),
        Attack(..) => unreachable!(),
    }
    Ok(None)
}

fn key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn lookup(text: &str) -> Option<usize> {
    let key = key(text);
    let name = match key.as_str() {
        "wind" | "air" => "windstrike",
        "water" => "waterstrike",
        "earth" => "earthstrike",
        "fire" => "firestrike",
        "highalch" => "highalchemy",
        "lowalch" => "lowalchemy",
        k => k,
    };
    SPELLS.iter().position(|s| self::key(s.name) == name)
}

impl WorldState {
    pub(super) fn cast(&mut self, name: &str, args: &str) {
        if let Err(err) = self.try_cast(name, args.trim()) {
            self.message(name, err);
        }
    }
    fn try_cast(&mut self, name: &str, args: &str) -> Result<()> {
        let p = self.players.get(name).ok_or("Not logged in.")?;
        if p.tears_session.is_some() {
            return Err("Finish collecting the Tears of Guthix before casting spells.");
        }
        if args.eq_ignore_ascii_case("off") {
            let p = self.players.get_mut(name).unwrap();
            if p.spell != u8::MAX {
                p.spell = u8::MAX;
                p.combat_target = None;
            }
            self.message(name, "Autocast disabled.");
            return Ok(());
        }
        let (index, target) = if let Some(index) = lookup(args) {
            (index, None)
        } else {
            let (spell, slot) = args
                .rsplit_once(' ')
                .ok_or("Choose a spell from the Magic tab.")?;
            let index = lookup(spell).ok_or("Unknown spell.")?;
            let (slot, id) = slot
                .split_once(':')
                .map_or((slot, None), |(s, id)| (s, Some(id)));
            let slot = slot
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or("Specify an inventory slot from 1 to 28.")?;
            let item = p
                .inventory
                .get(slot)
                .ok_or("That inventory slot is empty.")?;
            if id.is_some_and(|id| id.parse::<u16>().ok() != Some(item.id)) {
                return Err("The selected item has changed.");
            }
            (index, Some(item.id))
        };
        let spell = SPELLS[index];
        if spell.targets_item() != target.is_some() {
            return Err("Select the spell, then a matching inventory item.");
        }
        check(p, spell)?;
        if let Effect::Attack(..) = spell.effect {
            self.players.get_mut(name).unwrap().spell = index as u8;
            self.disarm_special(name);
            self.message(name, &format!("Selected spell: {}.", spell.name));
            return Ok(());
        }
        if self.tick_count < p.next_cast {
            return Err("You need to wait before casting again.");
        }
        if let Effect::Teleport(..) = spell.effect {
            if p.tutorial_step.is_some()
                || p.teleblock_ticks > 0
                || super::region::level(p.position) > 20
            {
                return Err("A magical force prevents you from teleporting.");
            }
            let gate = match spell.name {
                "Watchtower" => Some(q::WATCHTOWER),
                _ => None,
            };
            if gate.is_some_and(|q| p.quests.get(&q) != Some(&STAGE_COMPLETE)) {
                return Err("Complete the required quest before using this teleport.");
            }
            if spell.name == "Ardougne" && !p.ardougne_teleport {
                return Err("Read the magic scroll to learn the Ardougne Teleport spell first.");
            }
        }
        if let Effect::Orb(obj, ..) = spell.effect {
            if !nearby(self, p, obj) {
                return Err("Stand next to the matching elemental obelisk.");
            }
        }
        if let Effect::Farming(fertilise) = spell.effect {
            self.farming_spell(name, fertilise, false)?;
        }
        let p = self.players.get_mut(name).unwrap();
        let inventory = p.inventory.clone();
        pay(p, spell)?;
        let extra = match transform(p, &self.item_defs, spell.effect, target.unwrap_or(0)) {
            Ok(result) => result,
            Err(err) => {
                p.inventory = inventory;
                return Err(err);
            }
        };
        if let Effect::Farming(fertilise) = spell.effect {
            if let Err(err) = self.farming_spell(name, fertilise, true) {
                self.players.get_mut(name).unwrap().inventory = inventory;
                return Err(err);
            }
        }
        self.players.get_mut(name).unwrap().next_cast = self.tick_count + 5;
        self.play_sequence(name, spell.sequence);
        if let Effect::Teleport(x, y) = spell.effect {
            self.teleport_player(name, x, y, &format!("You teleport to {}.", spell.name));
        } else {
            self.message(name, &format!("You cast {}.", spell.name));
        }
        if let Some((skill, xp)) = extra {
            self.award_xp(name, skill, xp);
        }
        self.diary_event(name, super::diary::Event::Cast(spell.name));
        self.award_xp(name, skill_id::MAGIC, spell.xp);
        self.send_item_panels(name);
        Ok(())
    }

    pub(super) fn magic_scenery(&mut self, name: &str, id: u16) -> bool {
        if let Some(spell) = SPELLS
            .iter()
            .find(|s| matches!(s.effect, Effect::Orb(oid, _) if oid == id))
        {
            self.cast(name, spell.name);
            return true;
        }
        let (book, level, quest) = match id {
            6552 => (ANCIENT, 50, q::DESERT_TREASURE),
            17010 => (LUNAR, 65, q::LUNAR_DIPLOMACY),
            _ => return false,
        };
        if !self.players.get(name).is_some_and(|p| nearby(self, p, id)) {
            self.message(name, "Stand next to the altar to change spellbooks.");
            return true;
        }
        let p = self.players.get_mut(name).unwrap();
        if p.skills.levels()[skill_id::MAGIC] < level
            || p.quests.get(&quest) != Some(&STAGE_COMPLETE)
        {
            self.message(
                name,
                if book == ANCIENT {
                    "You need 50 Magic and Desert Treasure."
                } else {
                    "You need 65 Magic and Lunar Diplomacy."
                },
            );
            return true;
        }
        p.spellbook = if p.spellbook == book { STANDARD } else { book };
        if book == ANCIENT {
            p.prayer_points = 0;
            p.active_prayers = 0;
        }
        p.spell = 255;
        p.combat_target = None;
        let current = p.spellbook;
        self.play_sequence(name, 645);
        self.send_to(name, &[OPCODE_BOOK, current]);
        self.message(
            name,
            &format!("{} spellbook activated.", BOOKS[current as usize]),
        );
        true
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Hex {
    pub frozen_until: u64,
    pub attack: u8,
    pub strength: u8,
    pub defence: u8,
    expires: [u64; 3],
}
impl Hex {
    pub(super) fn active(&mut self, tick: u64) -> bool {
        for (stat, end) in [&mut self.attack, &mut self.strength, &mut self.defence]
            .into_iter()
            .zip(self.expires)
        {
            if tick >= end {
                *stat = 0;
            }
        }
        tick < self.frozen_until || self.expires.iter().any(|&end| tick < end)
    }
}

pub(super) fn combat(p: &mut Player, spell: u8, npc: u16, tick: u64) -> Result<(Spell, u32)> {
    let spell = *SPELLS.get(usize::from(spell)).ok_or("Invalid spell.")?;
    let Effect::Attack(mut max, _) = spell.effect else {
        return Err("Select a combat spell.");
    };
    pay(p, spell)?;
    if spell.name.ends_with("Bolt") && p.equipment.iter().any(|s| s.id == 777) {
        max += 3;
    }
    if spell.name.ends_with("Strike") && npc == 205 {
        max = 8 + max / 2;
    }
    p.next_cast = tick + 5;
    Ok((spell, max))
}

/// A launch-time damage roll tied to one NPC incarnation.
#[derive(Clone, Debug)]
pub(super) struct PendingHit {
    pub caster: String,
    pub caster_uid: i64,
    pub target: u16,
    pub generation: u64,
    pub spell: Spell,
    pub damage: u32,
    pub at: u64,
}

/// MagicSwingHandler measures Euclidean distance at launch. CombatPulse
/// visualizes at T - 1 and applies damage at T (reference 88f3482b).
pub(super) fn hit_delay(spell: Spell, from: Position, target: Position) -> u64 {
    let dx = f64::from(from.x.abs_diff(target.x));
    let dy = f64::from(from.y.abs_diff(target.y));
    2 + (dx.hypot(dy) * 0.5).ceil() as u64 + u64::from(spell.name.ends_with("Blitz"))
}

/// Combat audio from the four elemental families, four ancient families,
/// CurseSpells and BindSpell at reference revision 88f3482b. CombatSpell
/// adds 20 client cycles to each sound. MagicSwingHandler returns 2 + ceil(Euclidean distance / 2) ticks.
/// CombatPulse visualizes the impact one tick earlier, then applies damage
/// on the following tick. Each server tick is 30 client cycles.
/// Native combat has no separate accuracy flag. Damaging spells use splash
/// on zero damage. Pure curses and Bind retain their normal effect sound.
pub(super) fn combat_audio(
    spell: Spell,
    from: Position,
    target: Position,
    hit: bool,
) -> Option<rs2009_protocol::packets::SpellSequence> {
    let (cast_sound, impact_sound) = match spell.name {
        "Bind" => (101, 99),
        "Blood Barrage" => (106, 102),
        "Blood Blitz" => (106, 104),
        "Blood Burst" => (106, 105),
        "Blood Rush" => (108, 110),
        "Confuse" => (119, 121),
        "Curse" => (127, 126),
        "Earth Blast" => (128, 129),
        "Earth Bolt" => (130, 131),
        "Earth Strike" => (132, 133),
        "Earth Wave" => (134, 135),
        "Enfeeble" => (148, 150),
        "Entangle" => (151, 153),
        "Fire Blast" => (155, 156),
        "Fire Bolt" => (157, 158),
        "Fire Strike" => (160, 161),
        "Fire Wave" => (162, 163),
        "Ice Barrage" => (171, 168),
        "Ice Blitz" => (171, 169),
        "Ice Burst" => (171, 170),
        "Ice Rush" => (171, 173),
        "Shadow Barrage" => (178, 175),
        "Shadow Blitz" => (178, 176),
        "Shadow Burst" => (178, 177),
        "Shadow Rush" => (178, 179),
        "Smoke Barrage" => (183, 180),
        "Smoke Blitz" => (183, 181),
        "Smoke Burst" => (183, 182),
        "Smoke Rush" => (183, 185),
        "Snare" => (3003, 3002),
        "Stun" => (3004, 3005),
        "Vulnerability" => (3009, 3008),
        "Water Blast" => (207, 208),
        "Water Bolt" => (209, 210),
        "Water Strike" => (211, 212),
        "Water Wave" => (213, 214),
        "Weaken" => (3011, 3010),
        "Wind Blast" => (216, 217),
        "Wind Bolt" => (218, 219),
        "Wind Strike" => (220, 221),
        "Wind Wave" => (222, 223),
        _ => return None,
    };
    let visual_ticks = (hit_delay(spell, from, target) - 1) as u16;
    Some(rs2009_protocol::packets::SpellSequence {
        sequence: spell.sequence,
        cast_sound,
        impact_sound: if hit { impact_sound } else { 227 },
        cast_delay: 20,
        impact_delay: visual_ticks.saturating_mul(30).saturating_add(20),
        repeats: 1,
    })
}

/// CombatSpell.playGlobalAudio uses radius eight at the location of each
/// event. Keep recipient selection at emission time; the client evaluates its
/// listener again after the 20-cycle and intrinsic sound delays.
pub(super) fn positional_effect(
    sound: u16,
    source: Position,
) -> rs2009_protocol::packets::PositionalEffect {
    rs2009_protocol::packets::PositionalEffect {
        sound,
        x: source.x,
        y: source.y,
        plane: source.plane,
        radius: 8,
        repeats: 1,
        delay: 20,
    }
}

impl WorldState {
    pub(super) fn broadcast_positional_effect(
        &self,
        effect: rs2009_protocol::packets::PositionalEffect,
    ) {
        let source = Position {
            x: effect.x,
            y: effect.y,
            plane: effect.plane,
        };
        let frame = effect.frame();
        for (name, tx) in &self.sessions {
            if self.players.get(name).is_some_and(|p| {
                p.position.plane == source.plane
                    && chebyshev(&p.position, &source) <= i32::from(effect.radius)
            }) {
                let _ = tx.send(frame.clone());
            }
        }
    }

    pub(super) fn tick_spell_audio(&self) {
        for hit in &self.spell_hits {
            // The server advances one tick at a time: emit once at the same
            // T - 1 boundary as CombatPulse.visualizeImpact, before HP damage.
            if hit.at.saturating_sub(1) != self.tick_count {
                continue;
            }
            let Some(caster) = self
                .players
                .get(&hit.caster)
                .filter(|p| p.uid == hit.caster_uid && p.current_hp > 0)
            else {
                continue;
            };
            let Some(target) = self.npcs.iter().find(|npc| {
                npc.index == hit.target
                    && npc.alive()
                    && npc.hp > 0
                    && self.npc_generations.get(&hit.target).copied().unwrap_or(0) == hit.generation
            }) else {
                continue;
            };
            if !self.family_can_attack(&hit.caster, hit.target)
                || !self.troll_combat_allowed(&hit.caster, hit.target)
            {
                continue;
            }
            if target.npc_id == 7711
                && !super::adventures::priest_in_peril::guardian_attack_allowed(
                    caster,
                    target.position,
                )
            {
                continue;
            }
            let landed = hit.damage > 0 || matches!(hit.spell.effect, Effect::Attack(0, _));
            if let Some(audio) = combat_audio(hit.spell, caster.position, target.position, landed) {
                self.broadcast_positional_effect(positional_effect(
                    audio.impact_sound,
                    target.position,
                ));
            }
        }
    }
}

pub(super) fn impact(
    p: &mut Player,
    npc: &mut LiveNpc,
    spell: Spell,
    damage: u32,
    tick: u64,
    hexes: &mut HashMap<u16, Hex>,
) {
    let Effect::Attack(_, impact) = spell.effect else {
        return;
    };
    match impact {
        Impact::Damage => (),
        Impact::Heal => p.current_hp = (p.current_hp + (damage / 4) as i32).min(p.max_hp()),
        Impact::Poison(severity) => {
            if severity > npc.poison_severity {
                npc.poison_severity = severity;
                npc.poison_owner = Some(p.uid);
                npc.poison_ticks = crate::conditions::POISON_INTERVAL;
            }
        }
        Impact::Freeze(ticks) => {
            let h = hexes.entry(npc.index).or_default();
            if h.frozen_until <= tick {
                h.frozen_until = tick + u64::from(ticks);
            }
        }
        effect => {
            let h = hexes.entry(npc.index).or_default();
            let (stat, end, amount) = match effect {
                Impact::DrainAttack(n) => (&mut h.attack, &mut h.expires[0], n),
                Impact::DrainStrength(n) => (&mut h.strength, &mut h.expires[1], n),
                Impact::DrainDefence(n) => (&mut h.defence, &mut h.expires[2], n),
                _ => unreachable!(),
            };
            if amount >= *stat {
                *stat = amount;
                *end = tick + 100;
            }
        }
    }
    if spell.book == STANDARD && impact != Impact::Damage {
        p.spell = 255;
        p.combat_target = None;
    }
}

#[cfg(test)]
mod tests;
