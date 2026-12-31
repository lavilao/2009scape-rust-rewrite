//! The revision 530 spell catalogue shared by the native tab and game server.
//! Levels, costs and base XP follow the 2009Scape server at 86f4fa950f17,
//! content/global/skill/magic and core/game/node/entity/combat/spell/SpellType.
//! The index is a native autocast selector, never a revision 530 widget id.
pub const OPCODE_BOOK: u8 = 115;
pub const STANDARD: u8 = 0;
pub const ANCIENT: u8 = 1;
pub const LUNAR: u8 = 2;
pub const BOOKS: [&str; 3] = ["Standard", "Ancient", "Lunar"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Damage,
    Freeze(u8),
    DrainAttack(u8),
    DrainStrength(u8),
    DrainDefence(u8),
    Poison(u16),
    Heal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Attack(u32, Impact),
    Teleport(u16, u16),
    Alchemy(bool),
    Superheat,
    Enchant(u8),
    Orb(u16, u16),
    Humidify,
    Cure,
    HunterKit,
    StringAmulet,
    Plank,
    BakePie,
    Superglass,
    Farming(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct Spell {
    pub book: u8,
    pub name: &'static str,
    pub level: u8,
    pub xp: f64,
    pub sequence: u16,
    pub effect: Effect,
    pub runes: &'static [(u16, u32)],
}
impl Spell {
    pub fn targets_item(self) -> bool {
        matches!(
            self.effect,
            Alchemy(_) | Superheat | Enchant(_) | StringAmulet | Plank | BakePie
        )
    }
}
use Effect::*;
use Impact::*;
macro_rules! spell {
    ($book:expr, $name:expr, $level:expr, $xp:expr, $anim:expr, $effect:expr, $($rune:literal:$qty:literal),+) => {
        Spell { book:$book, name:$name, level:$level, xp:$xp, sequence:$anim, effect:$effect, runes:&[$(($rune, $qty)),+] }
    };
}

pub const SPELLS: &[Spell] = &[
    spell!(STANDARD, "Wind Strike", 1, 5.5, 711, Attack(2, Damage), 558:1, 556:1),
    spell!(STANDARD, "Water Strike", 5, 7.5, 711, Attack(4, Damage), 558:1, 555:1, 556:1),
    spell!(STANDARD, "Earth Strike", 9, 9.5, 711, Attack(6, Damage), 558:1, 557:2, 556:1),
    spell!(STANDARD, "Fire Strike", 13, 11.5, 711, Attack(8, Damage), 558:1, 554:3, 556:2),
    spell!(STANDARD, "Confuse", 3, 13.0, 716, Attack(0, DrainAttack(5)), 559:1, 557:2, 555:3),
    spell!(STANDARD, "Enchant 1", 7, 17.5, 719, Enchant(1), 564:1, 555:1),
    spell!(STANDARD, "Weaken", 11, 21.0, 716, Attack(0, DrainStrength(5)), 559:1, 557:2, 555:3),
    spell!(STANDARD, "Wind Bolt", 17, 13.5, 711, Attack(9, Damage), 562:1, 556:2),
    spell!(STANDARD, "Curse", 19, 29.0, 716, Attack(0, DrainDefence(5)), 559:1, 557:3, 555:2),
    spell!(STANDARD, "Bind", 20, 30.0, 710, Attack(0, Freeze(9)), 561:2, 557:3, 555:3),
    spell!(STANDARD, "Low Alchemy", 21, 31.0, 9623, Alchemy(false), 554:3, 561:1),
    spell!(STANDARD, "Water Bolt", 23, 16.5, 711, Attack(10, Damage), 562:1, 555:2, 556:2),
    spell!(STANDARD, "Varrock", 25, 35.0, 714, Teleport(3213, 3424), 554:1, 556:3, 563:1),
    spell!(STANDARD, "Enchant 2", 27, 37.0, 719, Enchant(2), 564:1, 556:3),
    spell!(STANDARD, "Earth Bolt", 29, 19.5, 711, Attack(11, Damage), 562:1, 557:3, 556:2),
    spell!(STANDARD, "Lumbridge", 31, 41.0, 714, Teleport(3221, 3219), 557:1, 556:3, 563:1),
    spell!(STANDARD, "Fire Bolt", 35, 22.5, 711, Attack(12, Damage), 562:1, 554:4, 556:3),
    spell!(STANDARD, "Falador", 37, 47.0, 714, Teleport(2965, 3378), 555:1, 556:3, 563:1),
    spell!(STANDARD, "Wind Blast", 41, 25.5, 711, Attack(13, Damage), 560:1, 556:3),
    spell!(STANDARD, "Superheat", 43, 53.0, 725, Superheat, 554:4, 561:1),
    spell!(STANDARD, "Camelot", 45, 55.5, 714, Teleport(2758, 3478), 556:5, 563:1),
    spell!(STANDARD, "Water Blast", 47, 28.5, 711, Attack(14, Damage), 560:1, 555:3, 556:3),
    spell!(STANDARD, "Enchant 3", 49, 59.0, 719, Enchant(3), 564:1, 554:5),
    spell!(STANDARD, "Snare", 50, 60.0, 710, Attack(3, Freeze(17)), 561:3, 557:4, 555:4),
    spell!(STANDARD, "Ardougne", 51, 61.0, 714, Teleport(2662, 3307), 555:2, 563:2),
    spell!(STANDARD, "Earth Blast", 53, 31.5, 711, Attack(15, Damage), 560:1, 557:4, 556:3),
    spell!(STANDARD, "High Alchemy", 55, 65.0, 9631, Alchemy(true), 554:5, 561:1),
    spell!(STANDARD, "Water Orb", 56, 66.0, 726, Orb(2151, 571), 564:3, 555:30),
    spell!(STANDARD, "Enchant 4", 57, 67.0, 719, Enchant(4), 564:1, 557:10),
    spell!(STANDARD, "Watchtower", 58, 68.0, 714, Teleport(2549, 3112), 557:2, 563:2),
    spell!(STANDARD, "Fire Blast", 59, 34.5, 711, Attack(16, Damage), 560:1, 554:5, 556:4),
    spell!(STANDARD, "Earth Orb", 60, 70.0, 726, Orb(29415, 575), 564:3, 557:30),
    spell!(STANDARD, "Wind Wave", 62, 36.0, 711, Attack(17, Damage), 565:1, 556:5),
    spell!(STANDARD, "Fire Orb", 63, 73.0, 726, Orb(2153, 569), 564:3, 554:30),
    spell!(STANDARD, "Water Wave", 65, 37.5, 711, Attack(18, Damage), 565:1, 555:7, 556:5),
    spell!(STANDARD, "Vulnerability", 66, 76.0, 729, Attack(0, DrainDefence(10)), 566:1, 557:5, 555:5),
    spell!(STANDARD, "Air Orb", 66, 76.0, 726, Orb(2152, 573), 564:3, 556:30),
    spell!(STANDARD, "Enchant 5", 68, 78.0, 719, Enchant(5), 564:1, 555:15, 557:15),
    spell!(STANDARD, "Earth Wave", 70, 40.0, 711, Attack(19, Damage), 565:1, 557:7, 556:5),
    spell!(STANDARD, "Enfeeble", 73, 83.0, 729, Attack(0, DrainStrength(10)), 566:1, 557:8, 555:8),
    spell!(STANDARD, "Fire Wave", 75, 42.5, 711, Attack(20, Damage), 565:1, 554:7, 556:5),
    spell!(STANDARD, "Entangle", 79, 89.0, 710, Attack(5, Freeze(25)), 561:4, 557:5, 555:5),
    spell!(STANDARD, "Stun", 80, 90.0, 729, Attack(0, DrainAttack(10)), 566:1, 557:12, 555:12),
    spell!(STANDARD, "Enchant 6", 87, 97.0, 719, Enchant(6), 564:1, 554:20, 557:20),
    spell!(ANCIENT, "Smoke Rush", 50, 30.0, 1978, Attack(15, Poison(10)), 560:2, 562:2, 554:1, 556:1),
    spell!(ANCIENT, "Shadow Rush", 52, 31.0, 1978, Attack(16, DrainAttack(10)), 566:1, 560:2, 562:2, 556:1),
    spell!(ANCIENT, "Paddewwa", 54, 64.0, 9599, Teleport(3098, 9882), 563:2, 554:1, 556:1),
    spell!(ANCIENT, "Blood Rush", 56, 33.0, 1978, Attack(17, Heal), 565:1, 560:2, 562:2),
    spell!(ANCIENT, "Ice Rush", 58, 34.0, 1978, Attack(18, Freeze(8)), 560:2, 562:2, 555:2),
    spell!(ANCIENT, "Senntisten", 60, 70.0, 9599, Teleport(3320, 3338), 566:1, 563:2),
    spell!(ANCIENT, "Smoke Burst", 62, 36.0, 1979, Attack(19, Poison(10)), 560:2, 562:4, 554:2, 556:2),
    spell!(ANCIENT, "Shadow Burst", 64, 37.0, 1979, Attack(20, DrainAttack(10)), 566:2, 560:2, 562:4, 556:1),
    spell!(ANCIENT, "Kharyrll", 66, 76.0, 9599, Teleport(3493, 3472), 563:2, 565:1),
    spell!(ANCIENT, "Blood Burst", 68, 39.0, 1979, Attack(21, Heal), 565:2, 560:2, 562:4),
    spell!(ANCIENT, "Ice Burst", 70, 40.0, 1979, Attack(22, Freeze(16)), 560:2, 562:4, 555:4),
    spell!(ANCIENT, "Lassar", 72, 82.0, 9599, Teleport(3003, 3470), 563:2, 555:4),
    spell!(ANCIENT, "Smoke Blitz", 74, 42.0, 1978, Attack(23, Poison(20)), 565:2, 560:2, 554:2, 556:2),
    spell!(ANCIENT, "Shadow Blitz", 76, 43.0, 1978, Attack(24, DrainAttack(10)), 566:2, 565:2, 560:2, 556:2),
    spell!(ANCIENT, "Dareeyak", 78, 88.0, 9599, Teleport(2966, 3696), 563:2, 554:3, 556:2),
    spell!(ANCIENT, "Blood Blitz", 80, 45.0, 1978, Attack(25, Heal), 565:4, 560:2),
    spell!(ANCIENT, "Ice Blitz", 82, 46.0, 1978, Attack(26, Freeze(24)), 565:2, 560:2, 555:3),
    spell!(ANCIENT, "Carrallangar", 84, 82.0, 9599, Teleport(3217, 3676), 566:2, 563:2),
    spell!(ANCIENT, "Smoke Barrage", 86, 48.0, 1979, Attack(27, Poison(20)), 565:2, 560:4, 554:4, 556:4),
    spell!(ANCIENT, "Shadow Barrage", 88, 48.0, 1979, Attack(28, DrainAttack(10)), 566:3, 565:2, 560:4, 556:4),
    spell!(ANCIENT, "Annakarl", 90, 100.0, 9599, Teleport(3287, 3883), 565:2, 563:2),
    spell!(ANCIENT, "Blood Barrage", 92, 51.0, 1979, Attack(29, Heal), 566:1, 565:4, 560:4),
    spell!(ANCIENT, "Ice Barrage", 94, 52.0, 1979, Attack(30, Freeze(32)), 565:2, 560:4, 555:6),
    spell!(ANCIENT, "Ghorrock", 96, 106.0, 9599, Teleport(2972, 3873), 563:2, 555:8),
    spell!(LUNAR, "Bake Pie", 65, 60.0, 4413, BakePie, 9075:1, 554:5, 555:4),
    spell!(LUNAR, "Cure Plant", 66, 60.0, 4413, Farming(false), 9075:1, 557:8),
    spell!(LUNAR, "Humidify", 68, 65.0, 4413, Humidify, 9075:1, 555:3, 554:1),
    spell!(LUNAR, "Moonclan", 69, 66.0, 9606, Teleport(2111, 3916), 9075:2, 563:1, 557:2),
    spell!(LUNAR, "Ourania", 71, 69.0, 9606, Teleport(2469, 3247), 9075:2, 563:1, 557:6),
    spell!(LUNAR, "Cure Me", 71, 69.0, 4413, Cure, 9075:2, 563:1, 564:2),
    spell!(LUNAR, "Hunter Kit", 71, 70.0, 4413, HunterKit, 9075:2, 557:2),
    spell!(LUNAR, "Waterbirth", 72, 71.0, 9606, Teleport(2527, 3739), 9075:2, 563:1, 555:1),
    spell!(LUNAR, "Barbarian", 75, 76.0, 9606, Teleport(2544, 3572), 9075:2, 563:2, 554:3),
    spell!(LUNAR, "Superglass Make", 77, 78.0, 4413, Superglass, 9075:2, 554:6, 556:10),
    spell!(LUNAR, "Khazard", 78, 80.0, 9606, Teleport(2656, 3157), 9075:2, 563:2, 555:4),
    spell!(LUNAR, "String Jewellery", 80, 83.0, 4413, StringAmulet, 9075:2, 557:10, 555:5),
    spell!(LUNAR, "Fertile Soil", 83, 87.0, 4413, Farming(true), 9075:3, 561:2, 557:15),
    spell!(LUNAR, "Fishing Guild", 85, 89.0, 9606, Teleport(2611, 3393), 9075:3, 563:3, 555:10),
    spell!(LUNAR, "Plank Make", 86, 90.0, 4413, Plank, 9075:2, 561:1, 557:15),
    spell!(LUNAR, "Catherby", 87, 92.0, 9606, Teleport(2804, 3433), 9075:3, 563:3, 555:10),
    spell!(LUNAR, "Ice Plateau", 89, 96.0, 9606, Teleport(2972, 3873), 9075:3, 563:3, 555:8),
];
