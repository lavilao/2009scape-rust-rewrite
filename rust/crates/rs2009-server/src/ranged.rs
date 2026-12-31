//! Ranged combat and special attacks (#73). Numeric behaviour follows the
//! 2009Scape RangeSwingHandler, CombatSwingHandler, Puncture, Snapshot and
//! QuickSmash handlers at 86f4fa950f17. Item bonuses, attack sequences and
//! speeds come from the shipped item_configs.json.
use crate::items::{slot, ItemDefs};
use crate::player::Player;
use crate::world::{CombatStyle, WorldState};
use rand::Rng;
use rs2009_db::saves::ItemStack;
use rs2009_protocol::packets::{skill_id, Stance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ammo {
    Arrow(u16),
    Bolt(u16),
    Training,
    Bone,
    Rack,
    Kebbit,
    Thrown,
}

// Tier numbers are the minimum bow or crossbow Ranged requirement.
fn ammo(id: u16) -> Option<Ammo> {
    use Ammo::*;
    Some(match id {
        882..=893 => Arrow([1, 1, 5, 20, 30, 40][usize::from(id - 882) / 2]),
        5616..=5627 => Arrow([1, 1, 5, 20, 30, 40][usize::from(id - 5616) % 6]),
        598 | 942 => Arrow(1),
        2532..=2541 => Arrow([1, 5, 20, 30, 40][usize::from(id - 2532) / 2]),
        78 => Arrow(5),
        4160 | 4172..=4175 => Arrow(50),
        11212 | 11217 | 11222 | 11227..=11229 => Arrow(60),
        877..=879 | 881 | 6061 | 6062 | 9236 => Bolt(1),
        9139..=9145 => Bolt([16, 26, 31, 36, 46, 61, 26][usize::from(id - 9139)]),
        9286..=9306 => Bolt([16, 26, 31, 36, 46, 61, 26][usize::from(id - 9286) % 7]),
        9237 | 9335 => Bolt(16),
        880 | 9238 => Bolt(26),
        9239 | 9336 => Bolt(31),
        13083..=13086 => Bolt(33),
        9240 | 9241 | 9337 | 9338 => Bolt(36),
        9242 | 9243 | 9339 | 9340 => Bolt(46),
        9244 | 9245 | 9341 | 9342 | 13280 => Bolt(61),
        9706 => Training,
        8882 => Bone,
        4740 => Rack,
        10158 | 10159 => Kebbit,
        800..=817
        | 825..=836
        | 863..=876
        | 3093
        | 3094
        | 5628..=5667
        | 6522
        | 11230
        | 11231
        | 11233
        | 11234 => Thrown,
        _ => return None,
    })
}

pub(crate) fn stackable(id: u16) -> bool {
    ammo(id).is_some()
}

fn accepts(id: u16) -> Option<Ammo> {
    use Ammo::*;
    Some(match id {
        839 | 841 => Arrow(1),
        843 | 845 => Arrow(5),
        847 | 849 | 10280 => Arrow(20),
        851 | 853 => Arrow(30),
        855 | 857 | 10282 => Arrow(40),
        859 | 861 | 6724 | 10284 => Arrow(50),
        11235 => Arrow(60),
        767 | 837 | 9174 | 11165 | 11167 => Bolt(1),
        9176 => Bolt(16),
        9177 => Bolt(26),
        9179 => Bolt(31),
        13081 => Bolt(33),
        9181 => Bolt(36),
        9183 => Bolt(46),
        9185 => Bolt(61),
        9705 => Training,
        8880 => Bone,
        4734 | 4934..=4937 => Rack,
        10156 => Kebbit,
        _ if ammo(id) == Some(Thrown) => Thrown,
        _ => return None,
    })
}

pub(crate) fn weapon(p: &Player) -> Option<u16> {
    p.equipment
        .iter()
        .find(|s| accepts(s.id).is_some())
        .map(|s| s.id)
}

pub(crate) fn reach(p: &Player) -> i32 {
    let Some(id) = weapon(p) else { return 1 };
    if id == 11235 {
        return 10;
    }
    let base = if accepts(id) == Some(Ammo::Thrown) {
        5
    } else {
        7
    };
    base + if p.combat_settings.stance == Stance::LongRange {
        2
    } else {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Special {
    Puncture,
    Snapshot,
    QuickSmash,
}

impl Special {
    fn equipped(p: &Player) -> Option<Self> {
        p.equipment.iter().find_map(|stack| match stack.id {
            1215 | 1231 | 5680 | 5698 => Some(Self::Puncture),
            861 => Some(Self::Snapshot),
            4153 => Some(Self::QuickSmash),
            _ => None,
        })
    }

    pub(crate) fn armed(p: &Player, style: CombatStyle) -> Option<Self> {
        if !p.combat_settings.armed || matches!(style, CombatStyle::Magic(_)) {
            return None;
        }
        Self::equipped(p).filter(|spec| p.combat_settings.energy >= spec.cost())
    }

    pub(crate) fn cost(self) -> u8 {
        match self {
            Self::Puncture => 25,
            Self::Snapshot => 55,
            Self::QuickSmash => 50,
        }
    }
    pub(crate) fn sequence(self) -> u16 {
        match self {
            Self::Puncture => 1062,
            Self::Snapshot => 1074,
            Self::QuickSmash => 1667,
        }
    }
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Puncture => "Puncture",
            Self::Snapshot => "Snapshot",
            Self::QuickSmash => "Quick Smash",
        }
    }
}

impl WorldState {
    pub(crate) fn disarm_special(&mut self, name: &str) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        if p.combat_settings.armed {
            p.combat_settings.armed = false;
            let frame = p.combat_settings.frame();
            self.send_to(name, &frame);
        }
    }
    pub(crate) fn toggle_special(&mut self, name: &str) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let Some(spec) = Special::equipped(p) else {
            self.message(
                name,
                "Equip a dragon dagger, magic shortbow or granite maul first.",
            );
            return;
        };
        if p.combat_settings.energy < spec.cost() {
            self.message(name, "You do not have enough special attack energy left.");
            return;
        }
        if !p.combat_settings.armed && spec == Special::QuickSmash && p.combat_target.is_none() {
            self.message(name, "Start fighting before using Quick Smash.");
            return;
        }
        p.combat_settings.armed = !p.combat_settings.armed;
        if p.combat_settings.armed {
            p.spell = 255;
        }
        let frame = p.combat_settings.frame();
        self.send_to(name, &frame);
    }

    pub(crate) fn set_stance(&mut self, name: &str, arg: Option<&str>) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        p.combat_settings.stance = match arg {
            Some("accurate") => Stance::Accurate,
            Some("rapid") => Stance::Rapid,
            Some("longrange") => Stance::LongRange,
            _ => {
                self.message(name, "Use ::stance accurate|rapid|longrange.");
                return;
            }
        };
        let frame = p.combat_settings.frame();
        self.send_to(name, &frame);
        self.announce_max_hit(name);
    }
}

#[derive(Debug, Clone, Copy)]
enum Source {
    Worn(usize),
    Pack(usize),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shot {
    source: Source,
    pub ammo: u16,
    pub max: u32,
    pub sequence: u16,
    pub speed: u8,
    pub arrows: u32,
    pub thrown: bool,
}

fn effective_level(p: &Player) -> i32 {
    i32::from(p.skills.levels()[skill_id::RANGED])
        + 8
        + if p.combat_settings.stance == Stance::Accurate {
            3
        } else {
            0
        }
}

pub(crate) fn prepare(p: &Player, defs: &ItemDefs) -> Result<Shot, &'static str> {
    let weapon = weapon(p).ok_or("Equip a ranged weapon.")?;
    let accepted = accepts(weapon).unwrap();
    let thrown = accepted == Ammo::Thrown;
    let worn = p.equipment.iter().enumerate().find(|(_, s)| {
        if thrown {
            s.id == weapon
        } else {
            defs.get(s.id)
                .is_some_and(|d| d.equipment_slot == slot::AMMO)
        }
    });
    let (source, stack) = if let Some((index, stack)) = worn {
        (Source::Worn(index), stack)
    } else if let Some((index, stack)) = p
        .inventory
        .iter()
        .enumerate()
        .find(|(_, s)| weapon == 841 && s.id == 882)
    {
        // Preserve the original starter kit and Tutorial Island shortcut.
        (Source::Pack(index), stack)
    } else {
        return Err("You have no ammunition equipped.");
    };
    let compatible = match (accepted, ammo(stack.id)) {
        (Ammo::Arrow(limit), Some(Ammo::Arrow(tier)))
        | (Ammo::Bolt(limit), Some(Ammo::Bolt(tier))) => tier <= limit,
        (x, Some(y)) => x == y,
        (_, None) => false,
    };
    if !compatible {
        return Err("You can't use that ammunition with this weapon.");
    }
    if matches!(stack.id, 4160 | 4172..=4175 | 13280) && p.skills.levels()[skill_id::SLAYER] < 55 {
        return Err("Using broad ammunition requires 55 Slayer.");
    }
    if stack.amount == 0 {
        return Err("You have run out of ammunition.");
    }
    let stats = defs.attack_stats(weapon);
    let speed = if stats.speed > 0 { stats.speed } else { 6 };
    let sequence = match (stats.sequence, accepted) {
        (0, Ammo::Arrow(_) | Ammo::Training) => 426,
        (0, _) => 4230,
        (seq, _) => seq,
    };
    let strength: i32 = p
        .equipment
        .iter()
        .filter(|s| {
            !defs
                .get(s.id)
                .is_some_and(|d| d.equipment_slot == slot::AMMO)
        })
        .map(|s| defs.attack_stats(s.id).ranged_strength)
        .sum();
    let ammo_strength = match stack.id {
        _ if thrown => 0,
        4172..=4175 => 28,
        _ => defs.attack_stats(stack.id).ranged_strength,
    };
    let max = ((effective_level(p) * (strength + ammo_strength + 64) + 320) / 640).max(0) as u32;
    Ok(Shot {
        source,
        ammo: stack.id,
        max,
        sequence,
        speed: (speed - u8::from(p.combat_settings.stance == Stance::Rapid)).max(1),
        arrows: if weapon == 11235 && stack.amount >= 2 {
            2
        } else {
            1
        },
        thrown,
    })
}

impl Shot {
    /// The original device saves the entire volley on 80% of rolls. The
    /// remaining fifth is less likely to leave retrievable ammunition.
    pub(crate) fn consume(
        self,
        p: &mut Player,
        defs: &ItemDefs,
        rng: &mut impl Rng,
    ) -> Option<ItemStack> {
        let ava = self.ammo != 4740 && p.equipment.iter().any(|s| matches!(s.id, 10498 | 10499));
        let blocked = ava
            && p.equipment.iter().any(|s| {
                let name = defs.name(s.id).to_ascii_lowercase();
                name.contains("platebody")
                    || name.contains("chainbody")
                    || name.contains("brassard")
            });
        if ava && !blocked && rng.gen_range(0..100) < 80 {
            return None;
        }
        let (items, index) = match self.source {
            Source::Worn(index) => (&mut p.equipment, index),
            Source::Pack(index) => (&mut p.inventory, index),
        };
        items[index].amount -= self.arrows;
        if items[index].amount == 0 {
            items.remove(index);
            if self.thrown {
                p.combat_target = None;
            }
        }
        let rate = if ava && !blocked { 0.33 } else { 1.0 };
        let level = f64::from(p.skills.levels()[skill_id::RANGED]);
        let bound = (5.0 * (1.0 + level * 0.01) * rate) as u32;
        (self.ammo != 4740 && rng.gen_range(0..bound.max(1)) != 0).then_some(ItemStack {
            id: self.ammo,
            amount: self.arrows,
        })
    }
}

/// Two independent accuracy and damage rolls for Puncture, Snapshot and
/// dark bows. The original Snapshot handler spends one ordinary bow shot.
pub(crate) fn roll_hits(
    p: &Player,
    defs: &ItemDefs,
    npc: u16,
    max: u32,
    shot: Option<Shot>,
    special: Option<Special>,
    rng: &mut impl Rng,
) -> [u32; 2] {
    let ranged = shot.is_some();
    let level = if ranged {
        effective_level(p)
    } else {
        i32::from(p.skills.levels()[skill_id::ATTACK]) + 8
    };
    let bonus: i32 = p
        .equipment
        .iter()
        .map(|s| {
            let stats = defs.attack_stats(s.id);
            if ranged {
                stats.ranged
            } else if special == Some(Special::QuickSmash) {
                stats.crush
            } else {
                stats.stab
            }
        })
        .sum();
    let multiplier = match special {
        Some(Special::Puncture) => 1.15,
        Some(Special::Snapshot) => 1.43,
        _ => 1.0,
    };
    let attack = f64::from(level * (64 + bonus).max(0)) * multiplier;
    let defence = (f64::from(crate::npcdata::stats(npc).map_or(1, |n| n.defence)) + 9.0) * 64.0;
    let chance = if attack > defence {
        1.0 - (defence + 2.0) / (2.0 * (attack + 1.0))
    } else {
        attack / (2.0 * (defence + 1.0))
    };
    let max = if special == Some(Special::Puncture) {
        max * 115 / 100
    } else {
        max
    };
    let double = matches!(special, Some(Special::Snapshot | Special::Puncture))
        || shot.is_some_and(|s| s.arrows == 2);
    let mut roll = || {
        if rng.gen_bool(chance) {
            rng.gen_range(0..=max)
        } else {
            0
        }
    };
    [roll(), if double { roll() } else { 0 }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{combat_style, SPAWN};
    use rand::{rngs::StdRng, SeedableRng};
    use rs2009_db::{
        accounts::{IronManMode, Rights},
        Db, PlayerSave,
    };
    use rs2009_protocol::packets::{self, item_action};
    use std::sync::OnceLock;

    fn defs() -> &'static ItemDefs {
        static DEFS: OnceLock<ItemDefs> = OnceLock::new();
        DEFS.get_or_init(|| {
            ItemDefs::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../game/data/item_configs.json"
            )))
            .unwrap()
        })
    }

    fn stack(id: u16, amount: u32) -> ItemStack {
        ItemStack { id, amount }
    }

    fn archer() -> Player {
        let mut p = Player::from_save(
            1,
            "archer",
            Rights::Player,
            IronManMode::None,
            &PlayerSave::default(),
            0,
        );
        p.skills.add_xp(skill_id::RANGED, 13_034_431.0, 1.0);
        p.inventory.clear();
        p
    }

    #[test]
    fn ranged_tiers_speed_strength_and_gates() {
        let mut p = archer();
        assert_eq!(
            defs().get(4160).unwrap().requirements,
            vec![(18, 55), (4, 50)]
        );
        for (bow, arrow, speed, max) in [
            (841, 882, 4, 12),
            (839, 884, 6, 13),
            (843, 886, 4, 14),
            (847, 888, 6, 15),
            (851, 890, 6, 16),
            (857, 892, 4, 19),
            (11235, 11212, 9, 21),
            (9185, 9144, 6, 31),
            (837, 877, 6, 13),
        ] {
            p.equipment = vec![stack(bow, 1), stack(arrow, 2)];
            let shot = prepare(&p, defs()).unwrap();
            assert_eq!((shot.speed, shot.max), (speed, max), "{bow} {arrow}");
            assert_eq!(shot.arrows, if bow == 11235 { 2 } else { 1 });
        }
        for (bow, ammo) in [
            (841, 892),
            (9185, 882),
            (837, 9144),
            (861, 11212),
            (9185, 13280),
        ] {
            p.equipment = vec![stack(bow, 1), stack(ammo, 2)];
            assert_eq!(combat_style(&p, defs()), CombatStyle::Ranged);
            assert!(prepare(&p, defs()).is_err());
        }
        p.skills.add_xp(skill_id::SLAYER, 13_034_431.0, 1.0);
        assert_eq!(prepare(&p, defs()).unwrap().max, 34);
        p.combat_settings.stance = Stance::Rapid;
        let rapid = prepare(&p, defs()).unwrap();
        assert_eq!((rapid.max, rapid.speed, rapid.sequence), (33, 5, 4230));
        assert_eq!(reach(&p), 7);
        p.combat_settings.stance = Stance::LongRange;
        assert_eq!(reach(&p), 9);
    }

    #[test]
    fn ranged_thrown_weapons_ignore_unrelated_quiver_and_stop_on_last_throw() {
        let mut p = archer();
        for (id, speed, max) in [(811, 3, 13), (868, 3, 15), (830, 6, 18)] {
            p.equipment = vec![stack(9144, 10), stack(id, 1)];
            p.combat_target = Some(1);
            let shot = prepare(&p, defs()).unwrap();
            assert_eq!((shot.speed, shot.max), (speed, max));
            shot.consume(&mut p, defs(), &mut StdRng::seed_from_u64(73));
            assert_eq!(p.equipment, vec![stack(9144, 10)]);
            assert_eq!(p.combat_target, None);
        }
    }

    #[test]
    fn ranged_ava_recovery_and_interference() {
        let mut rng = StdRng::seed_from_u64(73);
        let mut p = archer();
        for cape in [10498, 10499] {
            p.equipment = vec![stack(9185, 1), stack(9144, 1000), stack(cape, 1)];
            for _ in 0..1000 {
                prepare(&p, defs())
                    .unwrap()
                    .consume(&mut p, defs(), &mut rng);
            }
            assert!((750..850).contains(&p.count_item(9144)));
            p.equipment.push(stack(1115, 1));
            let before = p.count_item(9144);
            for _ in 0..50 {
                prepare(&p, defs())
                    .unwrap()
                    .consume(&mut p, defs(), &mut rng);
            }
            assert_eq!(p.count_item(9144), before - 50);
        }
    }

    #[test]
    fn ranged_specials_roll_independent_hits_with_correct_limits() {
        let mut rng = StdRng::seed_from_u64(73);
        let mut p = archer();
        p.skills.add_xp(skill_id::ATTACK, 13_034_431.0, 1.0);
        for (id, special, limit) in [
            (1215, Special::Puncture, 23),
            (861, Special::Snapshot, 20),
            (4153, Special::QuickSmash, 20),
        ] {
            p.equipment = vec![stack(id, 1), stack(892, 2)];
            let shot = prepare(&p, defs()).ok();
            let mut highest = [0; 2];
            for _ in 0..1000 {
                let hits = roll_hits(&p, defs(), 1, 20, shot, Some(special), &mut rng);
                for i in 0..2 {
                    highest[i] = highest[i].max(hits[i]);
                }
            }
            assert_eq!(highest, [limit, if id == 4153 { 0 } else { limit }]);
        }
    }

    #[test]
    fn ranged_live_equipment_and_special_attacks_on_world_ticks() {
        let mut world = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
        world.item_defs = defs().clone();
        let name = "archer";
        world.login_player(name, "pw").unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        assert!(world.attach_session(name, tx));
        let p = world.players.get_mut(name).unwrap();
        for skill in [
            skill_id::HITPOINTS,
            skill_id::STRENGTH,
            skill_id::RANGED,
            skill_id::ATTACK,
        ] {
            p.skills.add_xp(skill, 13_034_431.0, 1.0);
        }
        p.current_hp = 99;
        p.equipment = vec![stack(1277, 1), stack(1171, 1)];
        p.inventory = vec![
            stack(861, 1),
            stack(9185, 1),
            stack(9144, 3),
            stack(9144, 4),
        ];
        p.inventory
            .resize(Player::INVENTORY_CAPACITY, stack(526, 1));
        let before = (p.inventory.clone(), p.equipment.clone());
        assert!(!world.item_action(name, 0, item_action::EQUIP));
        let p = world.players.get_mut(name).unwrap();
        assert_eq!((&p.inventory, &p.equipment), (&before.0, &before.1));
        p.inventory.truncate(4);
        let target = world.npcs.iter_mut().find(|n| n.npc_id == 1).unwrap();
        target.position = SPAWN;
        target.hp = 1000;
        target.wander_radius = 0;
        target.wander_cooldown = 100;
        let index = target.index;
        for _ in 0..4 {
            assert!(world.item_action(name, 0, item_action::EQUIP));
        }
        assert_eq!(
            world.players[name].equipment,
            vec![stack(9185, 1), stack(9144, 7)]
        );
        assert!(world.attack_npc(name, index));
        world.step_tick();
        assert_eq!(world.players[name].combat_cooldown, 6);
        assert_eq!(world.players[name].count_item(9144), 6);
        let p = world.players.get_mut(name).unwrap();
        p.combat_cooldown = 0;
        p.equipment = vec![stack(861, 1), stack(9144, 3)];
        world.chat(name, "::special");
        world.step_tick();
        assert_eq!(world.players[name].combat_settings.energy, 100);
        assert!(!world.players[name].combat_settings.armed);
        assert_eq!(world.players[name].count_item(9144), 3);
        assert_eq!(world.players[name].combat_target, None);
        let p = world.players.get_mut(name).unwrap();
        p.equipment = vec![stack(861, 1), stack(892, 3)];
        assert!(world.attack_npc(name, index));
        world.chat(name, "::special");
        world.step_tick();
        assert_eq!(world.players[name].combat_settings.energy, 45);
        assert_eq!(world.players[name].count_item(892), 2);
        world.chat(name, "::spec");
        assert!(!world.players[name].combat_settings.armed);
        let p = world.players.get_mut(name).unwrap();
        p.equipment = vec![stack(1215, 1)];
        p.combat_cooldown = 0;
        world.chat(name, "::special");
        world.step_tick();
        assert_eq!(world.players[name].combat_settings.energy, 20);
        let p = world.players.get_mut(name).unwrap();
        p.equipment = vec![stack(4153, 1)];
        p.combat_settings.energy = 50;
        p.combat_cooldown = 6;
        world.chat(name, "::special");
        world.step_tick();
        assert_eq!(world.players[name].combat_settings.energy, 0);
        assert_eq!(world.players[name].combat_cooldown, 5);
        let mut seq = Vec::new();
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_PLAYER_SEQUENCE {
                seq.push(packets::decode_player_sequence(&frame[1..]).unwrap());
            }
        }
        assert_eq!(seq, vec![4230, 1074, 1062, 1667]);
        world.logout_player(name).unwrap();
        world.login_player(name, "pw").unwrap();
        assert_eq!(world.players[name].combat_settings.energy, 0);
        world.tick_count = 49;
        world.step_tick();
        assert_eq!(world.players[name].combat_settings.energy, 10);
    }
}
