//! Game state: local player, NPCs, chat, camera — and the software renderer
//! that draws the world + HUD into the screen buffer.

mod activities;
mod arenas;
mod atlas;
mod bank;
pub(crate) mod capes;
pub(crate) mod chat;
pub use chat::ChatHistory;
mod competition;
mod construction;
mod diary;
mod exchange;
mod fixed;
mod journal;
pub(crate) mod jukebox;
mod magic;
mod options;
mod original_inventory;
mod skilling_games;
mod social;

use crate::actor_heading::{ActorHeading, Stride};
use crate::camera3::Camera3;
use crate::hud_icons::{self, Orb};
use crate::itemdata::WornBonuses;
use crate::mesh;
use crate::models::{push_model, push_model_yaw, Animation, ModelCache};
use crate::render::{pack, Font, Screen, BLACK, CYAN, DARK, GOLD, GRAY, GREEN, RED, WHITE};
use crate::skills::{SkillState, SKILLS};
use crate::world::{Camera, WorldMap};
use rs2009_protocol::packets::{
    bank_action, item_action, trade_action, CharacterDesign, DialogueView, GroundItemView,
    InvItemView, NpcView, ObjectView, QuestView, ShopEntryView, TradeView,
};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

const MINIMAP_TOP: i32 = 5;
const MINIMAP_SIZE: i32 = 152;
const MINIMAP_SCALE: i32 = 4;

fn loc_size(width: u8, length: u8, shape: u8, angle: u8) -> [u16; 2] {
    let (width, length) = (u16::from(width.max(1)), u16::from(length.max(1)));
    match shape {
        10 | 11 if angle & 1 != 0 => [length, width],
        10 | 11 => [width, length],
        _ => [1, 1],
    }
}

fn loc_origin(
    map: &mut WorldMap,
    x: u16,
    y: u16,
    plane: u8,
    [width, length]: [u16; 2],
) -> [f32; 3] {
    let west = x.saturating_add(width / 2);
    let east = x.saturating_add(width.div_ceil(2));
    let south = y.saturating_add(length / 2);
    let north = y.saturating_add(length.div_ceil(2));
    let height = (map.corner_height(west, south, plane)
        + map.corner_height(east, south, plane)
        + map.corner_height(west, north, plane)
        + map.corner_height(east, north, plane))
        / 4.0;
    [
        f32::from(x) + f32::from(width) / 2.0,
        height,
        f32::from(y) + f32::from(length) / 2.0,
    ]
}

/// Commands the UI wants the session to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    ClaimDiary(u8),
    Options(rs2009_protocol::options::Options),
    CharacterDesign(CharacterDesign),
    TutorialInput(rs2009_protocol::packets::TutorialInput),
    Emote(u16),
    Walk {
        x: u16,
        y: u16,
        run: bool,
    },
    Chat(String),
    AttackNpc(u16),
    NpcTalk(u16),
    CapeShop(u16),
    Pickpocket(u16),
    Pickup {
        x: u16,
        y: u16,
        item_id: u16,
    },
    ItemAction {
        slot: u8,
        action: u8,
    },
    /// Use the item in `used` on the item in `target` (Herblore).
    UseItem {
        used: u8,
        target: u8,
    },
    ObjectAction {
        x: u16,
        y: u16,
    },
    BankControl(rs2009_protocol::bank::Control),
    BankAction {
        slot: u8,
        action: u8,
    },
    DialogueChoice(u8),
    ShopAction {
        npc_index: u16,
        item: u16,
        amount: u32,
        buy: bool,
    },
    TradeRequest(String),
    TradeAction {
        action: u8,
        index: u8,
        amount: u32,
    },
    Logout,
}

/// Events produced by the network session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    TearsView(rs2009_protocol::packets::TearsView),
    GolemView(rs2009_protocol::packets::GolemView),
    DigsiteView(rs2009_protocol::packets::DigsiteView),
    BarbarianTrainingView(rs2009_protocol::adventures::barbarian_training::View),
    RagAndBoneManView(rs2009_protocol::adventures::rag_and_bone_man::View),
    TribalTotemView(rs2009_protocol::adventures::tribal_totem::View),
    CurseOfZarosView(rs2009_protocol::packets::CurseOfZarosView),
    Music(std::collections::BTreeSet<u16>),
    Options(rs2009_protocol::options::Options),
    Exchange(rs2009_protocol::exchange::Exchange),
    Social(rs2009_protocol::social::SocialEvent),
    Nearby(Vec<rs2009_protocol::packets::NearbyPlayer>),
    Speech(String, String),
    PlayerSequence(u16),
    SpellSequence(rs2009_protocol::packets::SpellSequence),
    SpellAnimation(u16),
    PositionalEffect(rs2009_protocol::packets::PositionalEffect),
    PlayerSequenceDelayed(u16, u8),
    RemoteSequence(String, u16),
    RemoteSequenceDelayed(String, u16, u8),
    OpenBank,
    BankStatus(rs2009_protocol::bank::Status),
    Intro {
        step: Option<u8>,
        design: Option<CharacterDesign>,
    },
    Connected,
    LoginOk {
        rights: u8,
        message: String,
    },
    LoginFailed(u8),
    Message(String),
    RunEnergy(u8),
    Spellbook(u8),
    CombatSettings(rs2009_protocol::packets::CombatSettings),
    Overlay(u8),
    Skill {
        skill: u8,
        level: u8,
        xp: i32,
    },
    Region {
        x: u16,
        y: u16,
        plane: u8,
    },
    PlayerPos {
        x: u16,
        y: u16,
        plane: u8,
    },
    NpcList(Vec<NpcView>),
    NpcUpdate(NpcView),
    NpcRemove(u16),
    NpcSequence(rs2009_protocol::packets::NpcSequence),
    NpcHit(rs2009_protocol::packets::NpcHit),
    GroundItemList(Vec<GroundItemView>),
    GroundItemSpawn(GroundItemView),
    GroundItemRemove {
        x: u16,
        y: u16,
        item_id: u16,
    },
    Inventory(Vec<InvItemView>),
    Equipment(Vec<InvItemView>),
    Bank(Vec<InvItemView>),
    Dialogue(DialogueView),
    Shop {
        npc_index: u16,
        entries: Vec<ShopEntryView>,
    },
    TradeRequest(String),
    Trade(TradeView),
    TradeClose,
    QuestList(Vec<QuestView>),
    Diaries(Vec<rs2009_protocol::diary::Area>),
    ObjectList(Vec<ObjectView>),
    ObjectUpdate(ObjectView),
    Disconnected(String),
}

/// Classic NPC id → display name (client-side mirror of the server table).
pub fn npc_name(npc_id: u16) -> &'static str {
    if let Some(label) = rs2009_protocol::activities::npc(npc_id) {
        return label;
    }
    if let Some(label) = rs2009_protocol::arenas::npc(npc_id) {
        return label;
    }
    if let Some(value) = rs2009_protocol::adventures::actor(npc_id) {
        return value.label;
    }
    if npc_id == 61400 {
        return "Village merchant";
    }
    if let Some(cape) = rs2009_protocol::capes::master(npc_id) {
        return cape.seller;
    }
    if let Some(name) = rs2009_protocol::trails::npc_label(npc_id) {
        return name;
    }
    if let Some(name) = rs2009_protocol::summoning::npc_label(npc_id) {
        return name;
    }
    if let Some(name) = rs2009_protocol::hunter::npc_label(npc_id) {
        return name;
    }
    // ids verified against the real 530 cache npc definitions (index 18)
    match npc_id {
        6528..=6531 => "Grand Exchange clerk",
        8273 => "Turael",
        8274 => "Mazchna",
        1597 => "Vannaka",
        1598 => "Chaeldar",
        7780 => "Sumona",
        8275 => "Duradel",
        945 => "RuneScape Guide",
        943 => "Survival Expert",
        942 => "Master Chef",
        949 => "Quest Guide",
        948 => "Mining Instructor",
        944 => "Combat Instructor",
        947 => "Financial Advisor",
        954 => "Brother Brace",
        946 => "Magic Instructor",
        0 => "Hans",
        1 | 2 | 3 => "Man",
        4 | 5 | 6 => "Woman",
        7 => "Farmer",
        9 => "Guard",
        47 => "Rat",
        100 | 101 | 102 => "Goblin",
        182 | 183 | 184 | 185 => "Pirate",
        285 => "Veronica",
        286 => "Prof. Oddenstein",
        287 => "Ernest",
        288 => "NPC",
        300 => "Sedridor",
        307 => "Hetty",
        375 => "Redbeard Frank",
        2304 => "Sarah",
        2305 => "Vanessa",
        2306 => "Richard",
        2307 => "Alice",
        2572 => "Olivia",
        3021 => "Tool leprechaun",
        1037 | 2323..=2327 | 2330..=2344 | 2860 | 4560..=4562 | 8041 => "Gardener",
        376 => "Captain Tobias",
        377 => "Seaman Lorris",
        378 => "Seaman Thresnor",
        380 => "Customs officer",
        4974 => "Captain Barnaby",
        4536 | 4537 => "Lokar Searunner",
        4540 => "Captain Bentley",
        4650 => "Trader Stan",
        4651..=4656 => "Trader Crewmember",
        2291..=2294 | 2296 | 2298 | 3020 => "Rug Merchant",
        3809 => "Captain Dalbur",
        3810 => "Captain Bleemadge",
        3811 => "Captain Errdo",
        3812 | 3813 => "Gnome pilot",
        3391 => "General Wartface",
        3392 => "General Bentnoze",
        553 => "Aubury",
        706 => "Wizard Mizgog",
        708 | 709 => "Imp",
        741 => "Duke Horacio",
        922 => "Aggie",
        42 | 43 => "Sheep",
        278 => "Cook",
        // batch 3 (#58; ids + names verified against the 530 cache defs)
        7969 => "Explorer Jack",
        6739 => "Snow imp",
        8515 => "Yeti",
        608 => "Sir Amik Varze",
        611 => "Witch",
        755 => "Morgan",
        756 => "Dr Harlow",
        757 => "Count Draynor",
        2660 => "Reldo",
        547 => "Baraek",
        644 => "Straven",
        646 => "Curator Haig Halen",
        882 => "Gypsy Aris",
        883 => "Sir Prysin",
        884 => "Captain Rovin",
        881 => "Wizard Traiborn",
        879 => "Delrith",
        606 => "Squire",
        604 => "Thurgo",
        605 => "Sir Vyvin",
        923 => "Hassan",
        924 => "Osman",
        915 => "Leela",
        743 => "Ned",
        919 => "Lady Keli",
        916 => "Joe",
        747 => "Oziach",
        746 => "Oracle",
        745 => "Wormbrain",
        744 => "Klarense",
        742 => "Elvarg",
        753 => "Melzar the Mad",
        942 => "Master Chef",
        943 => "Survival Expert",
        944 => "Combat Instructor",
        945 => "RuneScape Guide",
        946 => "Magic Instructor",
        947 => "Financial Advisor",
        948 => "Mining Instructor",
        949 => "Quest Guide",
        952 => "Fishing spot",
        954 => "Brother Brace",
        2796 => "Skippy",
        // Use the shipped NPC table for the rest of the task variants.
        _ => {
            static NAMES: std::sync::OnceLock<HashMap<u16, String>> = std::sync::OnceLock::new();
            let names = NAMES.get_or_init(|| {
                let rows: Vec<serde_json::Value> =
                    serde_json::from_str(include_str!("../../../game/data/npc_stats.json"))
                        .expect("embedded NPC stats");
                rows.into_iter()
                    .filter_map(|row| {
                        Some((
                            u16::try_from(row["id"].as_u64()?).ok()?,
                            row["name"].as_str()?.to_owned(),
                        ))
                    })
                    .collect()
            });
            names.get(&npc_id).map_or("NPC", String::as_str)
        }
    }
}

/// Classic item id → label (client-side mirror of the server names).
pub fn item_name(id: u16) -> &'static str {
    if let Some(name) = rs2009_protocol::adventures::rag_and_bone_man::item_name(id) {
        return name;
    }
    if let Some(label) = rs2009_protocol::activities::item(id) {
        return label;
    }
    if let Some(label) = rs2009_protocol::competition::item(id) {
        return label;
    }
    if let Some(label) = rs2009_protocol::skilling_games::item(id) {
        return label;
    }
    if let Some(label) = rs2009_protocol::arenas::item(id) {
        return label;
    }
    if let Some(value) = rs2009_protocol::adventures::item_label(id) {
        return value;
    }
    if let Some(name) = rs2009_protocol::capes::item(id).and_then(|c| c.label(id)) {
        return name;
    }
    if let Some(name) = rs2009_protocol::diary::item_label(id) {
        return name;
    }
    if let Some(name) = rs2009_protocol::trails::item_label(id) {
        return name;
    }
    if let Some(name) = rs2009_protocol::construction::item(id) {
        return name;
    }
    if let Some(name) = rs2009_protocol::summoning::item_label(id) {
        return name;
    }
    match id {
        946 => "Knife",
        9978 => "Raw bird meat",
        10006 => "Bird snare",
        10008 => "Box trap",
        10010 => "Butterfly net",
        10012 => "Butterfly jar",
        10014 => "Black warlock",
        10016 => "Snowy knight",
        10018 => "Sapphire glacialis",
        10020 => "Ruby harvest",
        10033 => "Chinchompa",
        10034 => "Red chinchompa",
        10087..=10091 => "Coloured feathers",
        10092 => "Ferret",
        10105 => "Kebbit spike",
        10109 => "Kebbit teeth",
        10113 => "Kebbit claws",
        10115 => "Dark kebbit fur",
        10125 => "Spotted kebbit fur",
        10127 => "Dashing kebbit fur",
        10129 => "Barb-tail harpoon",
        10146 => "Orange salamander",
        10147 => "Red salamander",
        10148 => "Black salamander",
        10149 => "Swamp lizard",
        11238..=11256 if id % 2 == 0 => {
            rs2009_protocol::hunter::IMPLINGS[usize::from((id - 11238) / 2)]
        }
        11259 => "Magic butterfly net",
        11260 => "Impling jar",
        12535 => "Raw pawya meat",
        12551 => "Baby platypus",
        12567 => "Diseased kebbit fur",
        rs2009_protocol::hunter::VINE => "Withered vine",
        4155 => "Enchanted gem",
        4156 => "Mirror shield",
        4158 => "Leaf-bladed spear",
        4161 => "Bag of salt",
        4162 => "Rock hammer",
        4164 => "Face mask",
        4166 => "Earmuffs",
        4168 => "Nose peg",
        4170 => "Slayer's staff",
        4551 => "Spiny helmet",
        8921 => "Black mask",
        13263 => "Slayer helmet",
        13281..=13288 => "Ring of slaying",
        995 => "Coins",
        526 => "Bones",
        1351 => "Bronze axe",
        1265 => "Bronze pickaxe",
        590 => "Tinderbox",
        303 => "Small fishing net",
        1205 => "Bronze dagger",
        1277 => "Bronze sword",
        1171 => "Wooden shield",
        841 => "Shortbow",
        882 => "Bronze arrows",
        554 => "Fire rune",
        555 => "Water rune",
        556 => "Air rune",
        557 => "Earth rune",
        558 => "Mind rune",
        559 => "Body rune",
        560 => "Death rune",
        561 => "Nature rune",
        562 => "Chaos rune",
        563 => "Law rune",
        564 => "Cosmic rune",
        565 => "Blood rune",
        566 => "Soul rune",
        9075 => "Astral rune",
        567 => "Unpowered orb",
        569 => "Fire orb",
        571 => "Water orb",
        573 => "Air orb",
        575 => "Earth orb",
        1511 => "Logs",
        1521 => "Oak logs",
        317 => "Raw shrimps",
        436 => "Copper ore",
        438 => "Tin ore",
        // batch-2 quest items (mirrors the server table)
        1438 => "Air talisman",
        290 => "Research package",
        291 => "Research notes",
        1470 => "Red bead",
        1472 => "Yellow bead",
        1474 => "Black bead",
        1476 => "White bead",
        1478 => "Amulet of accuracy",
        286 => "Orange goblin mail",
        287 => "Blue goblin mail",
        288 => "Goblin mail",
        9054 => "Red goblin mail",
        1763 => "Red dye",
        1765 => "Yellow dye",
        1767 => "Blue dye",
        1769 => "Orange dye",
        1771 => "Green dye",
        1773 => "Purple dye",
        6955 => "Pink dye",
        1957 => "Onion",
        300 => "Rat's tail",
        221 => "Eye of newt",
        2146 => "Burnt meat",
        2132 => "Raw beef",
        276 => "Rubber tube",
        271 => "Pressure gauge",
        277 => "Oil can",
        431 => "Karamjan rum",
        952 => "Spade",
        4277 => "Treasure map",
        2357 => "Gold bar",
        // batch-3 quest items (#58; mirrors the server table)
        1549 => "Stake",
        1550 => "Garlic",
        1917 => "Beer",
        1965 => "Cabbage",
        763 | 765 => "Broken shield",
        2402 => "Silverlight",
        666 => "Portrait",
        668 => "Blurite ore",
        667 => "Blurite sword",
        2419 => "Wig",
        1013 => "Pink skirt",
        954 => "Rope",
        605 => "Bone key",
        1540 => "Anti-dragon shield",
        1791 => "Unfired bowl",
        1907 => "Wizard's mind bomb",
        301 => "Lobster pot",
        950 => "Silk",
        960 => "Plank",
        1539 => "Steel nails",
        1535 | 1536 | 1537 => "Map part",
        1538 => "Crandor map",
        4447 => "Antique lamp",
        _ => "Item",
    }
}

/// Real NPC examine texts (issue #92) — verbatim from the upstream
/// `npc_configs.json` dump for every id `npc_name` covers.
pub fn npc_examine(npc_id: u16) -> &'static str {
    match npc_id {
        0 => "Servant of the Duke of Lumbridge.",
        1..=6 => "One of 2009Scape's many citizens.",
        7 => "He grows the crops in this area.",
        9 => "He tries to keep order around here.",
        42 => "Freshly sheared.",
        43 => "White and fluffy.",
        47 => "A popular dwarven delicacy.",
        100..=102 => "An ugly green creature.",
        278 => "Lumbridge Castle's head cook.",
        285 => "She doesn't look too happy.",
        288 => "Yep. Definitely a chicken.",
        307 => "An old motherly witch with a curious smile and a hooked nose.",
        375 => "A pirate.",
        606 => "Indentured servant of a Knight.",
        611 => "The Black Knights' resident witch.",
        646 => "Curator of the museum.",
        741 => "Duke Horacio of Lumbridge.",
        742 => "Roar! A dragon!",
        745 => "A badly-behaved goblin.",
        753 => "He looks totally insane!",
        756 => "A retired vampyre hunter.",
        757 => "Stop looking and run!",
        7969 => "He looks like a professional explorer.",
        882 => "An old gypsy lady.",
        884 => "The head of the palace guard.",
        916 => "A crafter at the pinnacle of his art.",
        917 => "I wonder who he's guarding?",
        923 => "The emir's chief advisor and physician.",
        6739 => "It looks right at home here.",
        3391 | 3392 => "An ugly green creature.",
        _ => "",
    }
}

/// Real item examine texts (issue #92) — verbatim from the upstream
/// `item_configs.json` dump (curated where the dump has multi-part text).
pub fn item_examine(id: u16) -> &'static str {
    match id {
        271 => "It looks like part of a machine",
        276 => "It's slightly charred.",
        277 => "It's pretty full.",
        286 | 287 | 288 => "Armour designed to fit goblins.",
        290 => "This contains some vital research results.",
        291 => "Aubury's research notes.",
        300 => "A bit of rat.",
        301 => "Useful for catching lobsters.",
        303 => "Useful for catching small fish.",
        317 => "I should try cooking this.",
        436 | 438 => "This needs refining.",
        554..=557 => "One of the 4 basic elemental Runes.",
        558 => "Used for basic missile spells.",
        559 => "Used for Curse spells",
        590 => "Useful for lighting a fire.",
        668 => "Definitely blue.",
        763 | 765 => "Half of the Shield of Arrav.",
        841 => "A shortbow made of wood.",
        882 => "Arrows with bronze heads.",
        950 => "It's a sheet of silk.",
        954 => "A coil of rope.",
        960 => "A plank of wood!",
        995 => "Lovely money!",
        1171 => "A solid wooden shield.",
        1205 => "Short but pointy.",
        1265 => "Used for mining.",
        1277 => "A razor sharp sword.",
        1351 => "A woodcutter's hatchet.",
        1436 => "A small rock with magical properties.",
        1438 => "A mysterious power emanates from the talisman...",
        1470 => "A small round red bead.",
        1472 => "A small round yellow bead.",
        1474 => "A small round black bead.",
        1476 => "A small round white bead.",
        1511 => "A number of wooden logs.",
        1521 => "Logs cut from an Oak Tree.",
        1540 => "This provides partial protection from dragon-breath attacks.",
        1763 => "A little bottle of red dye.",
        1765 => "A little bottle of yellow dye.",
        1767 => "A little bottle of blue dye",
        1769 => "A little bottle of orange dye.",
        1771 => "A little bottle of green dye.",
        1773 => "A little bottle of purple dye.",
        6955 => "A little bottle of pink dye.",
        1957 => "A strong smelling onion.",
        1965 => "Yuck, I don't like cabbage.",
        2132 => "I need to cook this first.",
        2146 => "Oh dear, it's totally burnt!",
        2357 => "It's a bar of gold.",
        4447 => "I wonder what happens if I rub it.",
        _ => "",
    }
}

/// The real left-click verb for a world object id (issue #92).
pub fn object_verb(obj_id: u16) -> &'static str {
    match obj_id {
        rs2009_protocol::activities::STAR => return "Mine",
        rs2009_protocol::activities::CRATER => return "Inspect",
        _ => (),
    }
    if rs2009_protocol::competition::Game::from_id(obj_id).is_some() {
        return "Play";
    }
    if let Some(site) = rs2009_protocol::skilling_games::site(obj_id) {
        return site.1;
    }
    if let Some((_, back)) = rs2009_protocol::adventures::routes::route(obj_id) {
        return if back { "Return" } else { "Travel" };
    }
    if let Some(site) = rs2009_protocol::arenas::site(obj_id) {
        return site.1;
    }
    if rs2009_protocol::adventures::scenery(obj_id).is_some() {
        return "Inspect";
    }
    if let Some((_, verb)) = rs2009_protocol::construction::label(obj_id) {
        return verb;
    }
    if let Some((_, verb)) = rs2009_protocol::hunter::trap_label(obj_id) {
        return verb;
    }
    match obj_id {
        2151..=2153 | 29415 => "Charge",
        6552 | 17010 => "Pray-at",
        rs2009_protocol::summoning::OBELISK => "Infuse",
        9398 => "Deposit",
        7836..=7839 => "Use",
        172 => "Fill watering can",
        8550..=8557
        | 21950
        | 7847..=7850
        | 8150..=8153
        | 18816
        | 8388..=8391
        | 19147
        | 7962..=7965
        | 28919
        | 8173..=8176
        | 7577..=7580
        | 7572
        | 8337
        | 7771
        | 23760
        | 7807 => "Tend",
        12144 => "Carve canoe",
        1293 | 1294 | 1317 => "Travel",
        8338 | 8382 | 8383 => "Use",
        2082 => "Cross",
        1276 | 1278 | 3033..=3036 => "Chop down", // Tree, Oak
        2090 | 2094 | 2093 | 2106 | 2110 | 2491 | 3042 | 3043 => "Mine",
        316 => "Net",                  // fishing spot
        313 => "Pick-from",            // wheat
        2452..=2457 => "Enter",        // mysterious ruins
        2465..=2470 | 2492 => "Enter", // exit / essence portals
        2478..=2483 => "Craft-rune",   // the altars
        409 => "Pray at",
        11009 | 3044 => "Smelt", // furnace
        2782 | 2783 => "Smith",  // anvil
        9682 | 3039 => "Cook",
        3014..=3026 => "Open",
        4499 | 4500 => "Enter",
        6439 | 4493 | 4495 | 1755 | 3028 | 3030 => "Climb-up",
        36002 | 4494 | 4496 | 1759 | 3029 | 3031 => "Climb-down", // range
        4706 | 4708 | 2561 | 6163 | 34384 | 4874 | 6166 | 635 | 6574 | 34383 | 2560 | 14011
        | 7053 | 34387 | 2563 | 4278 | 4277 | 4705 | 4707 | 17031 | 2565 | 6164 | 34382 | 34386
        | 2562 | 6162 | 34385 | 4878 | 4877 | 4876 | 4875 | 19127 => "Steal-from",
        2566..=2570 | 2573 => "Search", // thievable chests (#70)
        // Agility course obstacles and shortcuts (#66)
        2295 | 2296 | 9322 | 9324 | 35997 | 35999 => "Walk-across",
        2332 | 3931 | 3932 | 3933 => "Cross",
        2285
        | 2286
        | 11844
        | 993
        | 3730
        | 7527
        | 12982
        | 19222
        | 22302
        | 29460
        | 33842
        | 34776
        | 39508..=39510 => "Climb-over",
        35970 => "Climb",
        2312 => "Walk-on",
        2314 | 2315 => "Climb-down",
        154 | 4058 => "Squeeze-through",
        9300 => "Jump-over",
        2644 => "Spin",    // spinning wheel
        2716 => "Operate", // mill hopper
        _ => "Use",
    }
}

/// True when the NPC has a "Pickpocket" option (#70), mirroring the
/// upstream `Pickpockets.kt` id lists.
pub fn is_pickpocketable(npc_id: u16) -> bool {
    if matches!(npc_id, 1128 | 1129) {
        return true;
    }
    matches!(
        npc_id,
        1..=6
            | 16
            | 24
            | 25
            | 170
            | 1086
            | 2683
            | 2684
            | 3224
            | 3915
            | 3226
            | 3227
            | 5924
            | 5923
            | 7
            | 1757
            | 1758
            | 1714
            | 1715
            | 15
            | 18
            | 187
            | 2267..=2269
            | 8122
            | 5752..=5768
            | 2234
            | 2235
            | 3299
            | 9
            | 32
            | 206
            | 296..=299
            | 344..=346
            | 368
            | 678
            | 812
            | 2699..=2703
            | 3228..=3233
            | 3241
            | 3407
            | 3408
            | 4307..=4311
            | 5919
            | 5920
            | 1305
            | 1306
            | 1308..=1314
            | 2462
            | 1880
            | 1881
            | 6174
            | 1926
            | 1921
            | 23
            | 26
            | 34
            | 1905
            | 20
            | 2256
            | 66..=68
            | 159..=161
            | 168
            | 169
            | 2249..=2251
            | 2371
            | 2649
            | 2650
            | 6002
            | 6004
            | 21
    )
}

/// The display name of a seeded world object (issue #92).
pub fn object_name(obj_id: u16) -> &'static str {
    match obj_id {
        rs2009_protocol::activities::STAR => return "Crashed star",
        rs2009_protocol::activities::CRATER => return "Star crater",
        _ => (),
    }
    if let Some(game) = rs2009_protocol::competition::Game::from_id(obj_id) {
        return game.board().0;
    }
    if let Some(site) = rs2009_protocol::skilling_games::site(obj_id) {
        return site.0;
    }
    if let Some((route, _)) = rs2009_protocol::adventures::routes::route(obj_id) {
        return route.name;
    }
    if let Some(site) = rs2009_protocol::arenas::site(obj_id) {
        return site.0;
    }
    if let Some(value) = rs2009_protocol::adventures::scenery(obj_id) {
        return value.label;
    }
    if let Some((label, _)) = rs2009_protocol::construction::label(obj_id) {
        return label;
    }
    if let Some((label, _)) = rs2009_protocol::hunter::trap_label(obj_id) {
        return label;
    }
    match obj_id {
        2151 => "Water obelisk",
        2152 => "Air obelisk",
        2153 => "Fire obelisk",
        29415 => "Earth obelisk",
        6552 => "Ancient altar",
        17010 => "Astral altar",
        rs2009_protocol::summoning::OBELISK => "Summoning obelisk",
        9398 => "Bank deposit box",
        7836..=7839 => "Compost bin",
        172 => "Water barrel",
        8550..=8557 | 21950 => "Allotment",
        7847..=7850 => "Flower patch",
        8150..=8153 | 18816 => "Herb patch",
        8388..=8391 | 19147 => "Tree patch",
        7962..=7965 | 28919 => "Fruit tree patch",
        8173..=8176 => "Hops patch",
        7577..=7580 => "Bush patch",
        7572 => "Belladonna patch",
        8337 => "Mushroom patch",
        7771 => "Cactus patch",
        23760 => "Evil turnip patch",
        7807 => "Calquat patch",
        12144 => "Canoe station",
        1293 | 1294 | 1317 => "Spirit tree",
        8338 | 8382 | 8383 => "Spirit tree patch",
        2082 => "Gangplank",
        1276 | 3033..=3036 => "Tree",
        1278 => "Oak",
        2090 | 2094 | 2093 | 2106 | 2110 | 3042 | 3043 => "Rocks",
        2491 => "Rune essence",
        316 => "Fishing spot",
        313 => "Wheat",
        2452..=2457 => "Mysterious ruins",
        2465..=2470 | 2492 => "Portal",
        2478..=2483 => "Altar",
        409 => "Prayer altar",
        11009 | 3044 => "Furnace",
        2782 | 2783 => "Anvil",
        9682 | 3039 => "Cooking range",
        3015 | 3016 | 3020..=3023 => "Gate",
        3014 | 3017..=3019 | 3024..=3026 => "Door",
        1755 | 1759 | 3028..=3031 => "Ladder",
        6439 => "Rope",
        36002 => "Well",
        4493..=4496 => "Staircase",
        4499 | 4500 => "Cave entrance",
        3045 => "Bank booth",
        2644 => "Spinning wheel",
        2716 => "Hopper",
        4706 | 4708 => "Vegetable stall",
        2561 | 6163 | 34384 => "Baker's stall",
        4874 | 6166 => "Crafting stall",
        635 | 6574 => "Tea stall",
        34383 | 2560 => "Silk stall",
        14011 => "Wine stall",
        7053 => "Market stall",
        34387 | 2563 | 4278 => "Fur stall",
        4277 | 4705 | 4707 => "Fish stall",
        17031 => "Crossbow stall",
        2565 | 6164 | 34382 => "Silver stall",
        34386 => "Spice stall",
        2562 | 6162 | 34385 => "Gem stall",
        4878 => "Scimitar stall",
        4877 => "Magic stall",
        4876 => "General stall",
        4875 => "Food stall",
        19127 => "Candles stall",
        2566..=2570 | 2573 => "Chest",
        2295 | 2296 | 9322 | 9324 | 35997 | 35999 | 2332 | 3931 | 3932 | 3933 => "Log balance",
        2285 | 2286 => "Obstacle net",
        35970 | 2314 | 2315 => "Tree branch",
        2312 => "Balancing rope",
        154 | 4058 => "Obstacle pipe",
        11844 => "Crumbling wall",
        9300 => "Fence",
        993 | 3730 | 7527 | 12982 | 19222 | 22302 | 29460 | 33842 | 34776 | 39508..=39510 => {
            "Stile"
        }
        _ => "Object",
    }
}

/// The real object examine text (issue #92) — from the upstream
/// `object_configs.json` examine dump.
pub fn object_examine(obj_id: u16) -> &'static str {
    match obj_id {
        rs2009_protocol::activities::STAR => "A fallen star. Bring a pickaxe and 10 Mining.",
        rs2009_protocol::activities::CRATER => {
            "A star landed here. Inspect the crater to find the latest impact."
        }
        1276 => "One of the most common trees in RuneScape.",
        1278 => "A commonly found tree.",
        2090 | 2094 | 2093 | 2106 | 2110 => "A rocky outcrop.",
        2491 => "A chunk of rune essence.",
        316 => "These fish look tasty.",
        313 => "A field of wheat.",
        2452..=2457 => "There's something behind these roots.",
        2465..=2470 | 2492 => "A portal from this mystical place.",
        2478..=2483 => "A mysterious altar.",
        409 => "Pray here to restore Prayer points.",
        11009 => "A hot furnace.",
        2782 => "An anvil.",
        9682 => "Ideal for cooking.",
        2644 => "Used for spinning thread.",
        2716 => "A machine for processing wheat.",
        _ => "An interesting object.",
    }
}

/// Attack level for the HUD label (updated by skill packets).
#[derive(Debug, Clone)]
pub struct LocalPlayer {
    pub x: u16,
    pub y: u16,
    pub plane: u8,
    pub attack_level: u8,
    pub hitpoints_level: u8,
}

impl Default for LocalPlayer {
    fn default() -> Self {
        Self {
            x: 3222,
            y: 3218,
            plane: 0,
            attack_level: 1,
            hitpoints_level: 10,
        }
    }
}

/// One entity's animation state machine: idle/walk from movement, plus
/// one-shot attack/death overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimState {
    Idle,
    Walk,
    Run,
    Attack,
    Dead,
}

/// Movement animation sets. Sequence ids verified against the real 530
/// cache (render animations in config group 32; combat animations from
/// the upstream singleplayer NPC configs).
fn movement_anims(npc_id: u16) -> (Option<u16>, Option<u16>, Option<u16>, Option<u16>) {
    // (idle, walk, attack, death)
    match npc_id {
        42 | 43 => (Some(5339), Some(5340), None, None), // sheep
        100 | 101 | 102 => (Some(6181), Some(6180), Some(6185), Some(6182)), // goblin
        9 => (Some(808), Some(819), Some(284), Some(287)), // guard
        278 => (Some(9870), Some(9869), None, None),     // cook
        0 => (Some(9870), Some(9869), None, None),       // hans
        _ => (Some(808), Some(819), Some(422), Some(836)), // humanoids
    }
}

pub(crate) fn is_door(id: u16) -> bool {
    const DOOR_OBJ_IDS: &[u16] = &[
        12348, 12349, 12350, 36844, 36845, 36846, 36847, 36848, 36912, 36913, 36914, 36915, 36916,
    ];
    DOOR_OBJ_IDS.contains(&id) || (3014..=3026).contains(&id)
}

/// Depleted (stump/empty) object swaps: render these instead while an
/// interactive object regenerates (verified ids from the cache).
pub fn depleted_object_id(obj_id: u16) -> Option<u16> {
    match obj_id {
        1276 | 1278 => Some(1342), // trees -> tree stump
        _ => None,
    }
}

/// The left-click action for an inventory item by id: food is eaten,
/// bones buried, logs lit, raw food cooked, everything else equips.
pub fn item_action_for(item_id: u16) -> u8 {
    match item_id {
        2957 | 2958 | 2963 | 2967 | 2968 => item_action::CHECK,
        2408 | 3102..=3104 | 3114 | 5588 => item_action::CHECK,
        1505
        | 1856
        | 4615
        | 4616
        | 679
        | 682
        | 683
        | 691..=693
        | 696
        | 699
        | 711
        | 11339
        | 11340 => item_action::READ,
        _ if rs2009_protocol::trails::action(item_id).is_some() => item_action::TRAIL,
        6961 | 6962 | 6965 | 1971 => item_action::EAT,
        391 | 397 | 2084 | 2191 | 2209 | 2259 => item_action::EAT,
        389 | 395 => item_action::COOK,
        9044 | 9046 | 9048 => item_action::RUB,
        _ if rs2009_protocol::summoning::action(item_id).is_some() => item_action::SUMMON,
        10006 | 10008 => item_action::LAY_TRAP,
        _ if rs2009_protocol::hunter::filled_jar(item_id).is_some() => item_action::RELEASE,
        // cooked food
        315 | 319 | 325 | 333 | 339 | 347 | 355 | 361 | 373 | 379 | 385 | 1969 | 2309 => {
            item_action::EAT
        }
        // poison cures / antidotes / karambwan (#75): clicked to eat/drink
        464 | 465 | 2446 | 175 | 177 | 179 | 5943 | 5945 | 5947 | 5949 | 5952 | 5954 | 5956
        | 5958 | 2448 | 181 | 183 | 185 | 10925 | 10927 | 10929 | 10931 | 4417 | 4419 | 4421
        | 4423 | 4842 | 4844 | 4846 | 4848 | 11437 | 11439 | 11433 | 11435 | 11501 | 11503
        | 11473 | 11475 | 3146 => item_action::EAT,
        // bones
        526 | 532 => item_action::BURY,
        // logs
        1511 | 1521 => item_action::LIGHT,
        // raw fish + raw beef
        317 | 327 | 331 | 335 | 341 | 345 | 349 | 359 | 371 | 377 | 2132 | 2148 => {
            item_action::COOK
        }
        // dyes: use on a goblin mail or cape, or mix two dyes (#109)
        1763 | 1765 | 1767 | 1769 | 1771 | 1773 | 6955 => item_action::DYE,
        // experience lamps (upstream Lamps.java, #112): rub to pick a skill
        6543 | 62250 | 2528 | 4447 | 12627 | 12628 | 13227 | 11137 | 11139 | 11141 | 11753
        | 11754 | 11755 | 11185 | 11186 | 11187 | 14574 | 14575 | 14576 | 14580 | 14581 | 14582
        | 14633 | 14634 | 14635 => item_action::RUB,
        // talismans (Runecrafting #59): locate the altar ruins
        1438 | 1448 | 1444 | 1440 | 1442 | 1446 => item_action::LOCATE,
        // grimy herbs (Herblore #67): left-click cleans them
        199 | 201 | 203 | 205 | 207 | 209 | 211 | 213 | 215 | 217 | 219 | 1525 | 1527 | 1529
        | 1531 | 1533 | 2485 | 3049 | 3051 | 12174 => item_action::CLEAN,
        // lit light sources (#110): left-click extinguishes them
        33 | 32 | 594 | 4531 | 4534 | 4524 | 4539 | 4550 | 4702 | 9065 | 5013 => {
            item_action::EXTINGUISH
        }
        // Activity invitations, barcrawl progress and stardust exchange directions.
        455 | 6798..=6807 | 13727 => item_action::CHECK,
        // damaged god books (#108): left-click checks the pages
        3839 | 3841 | 3843 | 4155 => item_action::CHECK,
        // filled god books (#108): left-click preaches
        3840 | 3842 | 3844 => item_action::PREACH,
        _ => item_action::EQUIP,
    }
}

/// The menu label of an inventory item's primary action (issue #92) —
/// the real 2009 option names.
pub fn item_action_label(item_id: u16) -> &'static str {
    match item_id {
        2957 | 2958 => return "Fill",
        2963 | 2968 => return "Cast bloom",
        679 => return "Search",
        2967 => return "Read",
        _ => {}
    }
    if matches!(item_id, 2408 | 3102..=3104 | 3114 | 5588) {
        return "Read";
    }
    if item_id == 2084 || is_drink_item(item_id) {
        return "Drink";
    }
    match item_action_for(item_id) {
        item_action::READ => "Read",
        item_action::EAT => "Eat",
        item_action::BURY => "Bury",
        item_action::LIGHT => "Light",
        item_action::COOK => "Cook",
        item_action::DYE => "Use",
        item_action::RUB => "Rub",
        item_action::LOCATE => "Locate",
        item_action::CLEAN => "Clean",
        item_action::EXTINGUISH => "Extinguish",
        item_action::TRAIL => rs2009_protocol::trails::action(item_id).unwrap_or("Use"),
        item_action::SUMMON => rs2009_protocol::summoning::action(item_id).unwrap_or("Use"),
        item_action::LAY_TRAP => "Lay",
        item_action::RELEASE => "Release",
        item_action::CHECK => "Check",
        item_action::PREACH => "Preach",
        item_action::SMELT => "Smelt",
        item_action::SMITH => "Smith",
        item_action::DROP => "Drop",
        item_action::UNEQUIP => "Remove",
        item_action::EQUIP => "Wear",
        _ => "Use",
    }
}

/// True for curative potion/mix items (#75): their menu verb is "Drink".
pub fn is_drink_item(item_id: u16) -> bool {
    matches!(
        item_id,
        2446 | 175
            | 177
            | 179
            | 5943
            | 5945
            | 5947
            | 5949
            | 5952
            | 5954
            | 5956
            | 5958
            | 2448
            | 181
            | 183
            | 185
            | 10925
            | 10927
            | 10929
            | 10931
            | 4417
            | 4419
            | 4421
            | 4423
            | 4842
            | 4844
            | 4846
            | 4848
            | 11437
            | 11439
            | 11433
            | 11435
            | 11501
            | 11503
            | 11473
            | 11475
    )
}

/// True for the enchanted jewellery pieces of upstream
/// `EnchantedJewellery.kt` (#107): they keep "Wear" as the left-click and
/// gain a "Rub" teleport option in the right-click menu.
pub fn is_enchanted_jewellery(item_id: u16) -> bool {
    matches!(
        item_id,
        // ring of dueling (8)..(1)
        2552 | 2554 | 2556 | 2558 | 2560 | 2562 | 2564 | 2566
        // amulet of glory (4)..(0) and glory (t) (4)..(0)
        | 1712 | 1710 | 1708 | 1706 | 1704
        | 10354 | 10356 | 10358 | 10360 | 10362
        // games necklace (8)..(1)
        | 3853 | 3855 | 3857 | 3859 | 3861 | 3863 | 3865 | 3867
        // digsite pendant (5)..(1)
        | 11194 | 11193 | 11192 | 11191 | 11190
        // combat bracelet (4)..(0)
        | 11118 | 11120 | 11122 | 11124 | 11126
        // skills necklace (4)..(0)
        | 11105 | 11107 | 11109 | 11111 | 11113
        // ring of slaying (8)..(1)
        | 13281 | 13282 | 13283 | 13284 | 13285 | 13286 | 13287 | 13288
        // ring of life
        | 2570
    )
}

/// A secondary right-click action for an inventory item (#107).
/// Today only enchanted jewellery adds "Rub" (teleport).
pub fn item_secondary_action(item_id: u16) -> Option<(u8, &'static str)> {
    if item_id == 2963 {
        Some((item_action::EQUIP, "Wield"))
    } else if is_enchanted_jewellery(item_id) && item_action_for(item_id) != item_action::RUB {
        Some((item_action::RUB, "Rub"))
    } else {
        None
    }
}

#[derive(Debug)]
enum AnimationRequest {
    Action(u16, u8),
    Movement,
}

/// Death presentation retains the original life snapshot after NpcRemove.
#[derive(Debug)]
struct NpcCorpse {
    life: crate::action_sequence::NpcLife,
    view: NpcView,
    remaining_ms: f32,
}

/// One entity's animation state. The model cache resolves sequence data and
/// movement and action requests retain their order between redraws.
#[derive(Debug)]
pub struct EntityAnim {
    idle: Option<u16>,
    walk: Option<u16>,
    attack: Option<u16>,
    death: Option<u16>,
    pub state: AnimState,
    seq_id: Option<u16>,
    frame: usize,
    frame_cycles: f32,
    finished: bool,
    action: crate::action_sequence::ActionSequence,
    queued_actions: VecDeque<AnimationRequest>,
    /// Last accepted movement update. The native server sends each step,
    /// even when two running steps arrive in the same redraw.
    last_pos: Option<(u16, u16, u8)>,
    // Presentation follows the ordered server steps without changing gameplay coordinates.
    origin: (u16, u16),
    steps: VecDeque<(u16, u16)>,
    progress: f32,
    paired: bool,
    running: bool,
    /// Only the native player uses the human BAS 1 directional sequence set.
    player_bas: bool,
    heading: ActorHeading,
}

impl EntityAnim {
    /// The native human player's stance and walk are from RT4 BAS 1.
    pub fn player() -> Self {
        let mut anim = Self::new(Some(808), Some(819), Some(422), Some(836));
        anim.player_bas = true;
        anim
    }

    fn for_npc(npc_id: u16, models: &mut ModelCache) -> Self {
        let (idle, walk, attack, death) = movement_anims(npc_id);
        let (idle, walk) = models.npc_movement(npc_id).unwrap_or((idle, walk));
        Self::new(idle, walk, attack, death)
    }

    fn new(idle: Option<u16>, walk: Option<u16>, attack: Option<u16>, death: Option<u16>) -> Self {
        Self {
            idle,
            walk,
            attack,
            death,
            state: AnimState::Idle,
            seq_id: idle,
            frame: 0,
            frame_cycles: 0.0,
            finished: false,
            action: Default::default(),
            queued_actions: VecDeque::new(),
            last_pos: None,
            origin: (0, 0),
            steps: VecDeque::new(),
            progress: 0.0,
            paired: false,
            running: false,
            player_bas: false,
            heading: ActorHeading::default(),
        }
    }

    fn reset_position(&mut self, x: u16, y: u16, plane: u8) {
        self.last_pos = Some((x, y, plane));
        self.steps.clear();
        self.origin = (x, y);
        self.progress = 0.0;
        self.paired = false;
        self.running = false;
        self.heading.stop_turning();
    }

    fn record_position(&mut self, x: u16, y: u16, plane: u8, running: bool) {
        let Some((ox, oy, old_plane)) = self.last_pos.replace((x, y, plane)) else {
            self.reset_position(x, y, plane);
            return;
        };
        let dx = i32::from(x) - i32::from(ox);
        let dy = i32::from(y) - i32::from(oy);
        let steps = dx.abs().max(dy.abs());
        if old_plane != plane || steps != 0 {
            // Keep packet order when a native action has not loaded its
            // sequence yet. A later action in the same update remains valid.
            self.queued_actions.push_back(AnimationRequest::Movement);
        }
        if old_plane != plane || steps > 2 {
            // A region/plane change or teleport is not a walking direction.
            self.reset_position(x, y, plane);
        } else if steps != 0 {
            if self.steps.len() >= 8 {
                self.reset_position(ox, oy, plane);
                self.last_pos = Some((x, y, plane));
            }
            if self.steps.is_empty() {
                self.heading.follow_step(dx, dy);
                self.running = running || steps == 2;
                self.paired = false;
            } else if self.progress < 0.5 {
                // Two updates from a run tick may arrive before the next redraw.
                self.running = true;
                self.paired = true;
            }
            self.steps.push_back((x, y));
        }
    }

    fn render_position(&self) -> (f32, f32) {
        let (x, y) = self.origin;
        let (tx, ty) = self.steps.front().copied().unwrap_or(self.origin);
        (
            f32::from(x) + (f32::from(tx) - f32::from(x)) * self.progress,
            f32::from(y) + (f32::from(ty) - f32::from(y)) * self.progress,
        )
    }

    fn observe_position(&mut self, x: u16, y: u16, plane: u8, elapsed_ms: f32) -> bool {
        self.record_position(x, y, plane, false);
        let mut remaining = elapsed_ms;
        while let Some(&(tx, ty)) = self.steps.front() {
            let span = if self.paired { 300.0 } else { 600.0 };
            let needed = span * (1.0 - self.progress);
            if remaining < needed {
                self.progress += remaining / span;
                break;
            }
            remaining -= needed;
            self.origin = (tx, ty);
            self.steps.pop_front();
            self.progress = 0.0;
            if let Some(&(nx, ny)) = self.steps.front() {
                self.heading
                    .follow_step(i32::from(nx) - i32::from(tx), i32::from(ny) - i32::from(ty));
            }
        }
        !self.steps.is_empty()
    }

    fn movement_sequence(&mut self, moving: bool) -> Option<u16> {
        if moving {
            // NpcList.processMovement slows a turning actor to a walk first.
            if self.player_bas && self.running && self.heading.aligned() {
                self.state = AnimState::Run;
                return Some(824);
            }
            self.state = AnimState::Walk;
            return if self.player_bas {
                match self.heading.stride() {
                    Stride::Forward => self.walk,
                    Stride::Backward => Some(820),
                    Stride::Counterclockwise => Some(821),
                    Stride::Clockwise => Some(822),
                }
            } else {
                self.walk
            };
        }
        self.state = AnimState::Idle;
        if self.player_bas && !self.heading.aligned() {
            Some(823)
        } else {
            self.idle
        }
    }

    /// Requests the attack sequence, using its cache replay settings.
    pub fn play_attack(&mut self) {
        if let Some(sequence) = self.attack {
            self.play_action(sequence);
        }
    }

    pub fn play_action(&mut self, sequence: u16) {
        self.queued_actions
            .push_back(AnimationRequest::Action(sequence, 0));
        if sequence == u16::MAX {
            self.seq_id = None;
            self.state = AnimState::Idle;
        } else {
            self.seq_id = Some(sequence);
            self.state = AnimState::Attack;
        }
        self.frame = 0;
        self.frame_cycles = 0.0;
        self.finished = false;
    }

    fn play_action_with_cache(&mut self, sequence: u16, delay: u8, seqs: &mut ModelCache) -> bool {
        self.queued_actions
            .push_back(AnimationRequest::Action(sequence, delay));
        self.apply_actions(seqs)
    }

    fn apply_actions(&mut self, seqs: &mut ModelCache) -> bool {
        let mut accepted = false;
        while let Some(request) = self.queued_actions.pop_front() {
            let AnimationRequest::Action(id, delay) = request else {
                self.action.movement_received();
                if self.action.id().is_none() && self.state == AnimState::Attack {
                    self.seq_id = None;
                    self.state = AnimState::Idle;
                }
                continue;
            };
            let definition = seqs.seq(id).unwrap_or_default();
            if self.action.request(id, delay, definition) {
                accepted = true;
                self.seq_id = self.action.id();
                self.state = if self.seq_id.is_some() {
                    AnimState::Attack
                } else {
                    AnimState::Idle
                };
                self.frame = self.action.visible_frame().map_or(0, |(frame, _)| frame);
                self.frame_cycles = 0.0;
                self.finished = false;
            }
        }
        accepted
    }

    /// Advances `delta_ms` of client time (20 ms client cycles, like the
    /// period clients), switching idle/walk on movement and looping
    /// movement animations. Actions use their cache replay settings, while
    /// death sequences play once.
    /// Returns the current keyframe as (skeleton id, frame index).
    pub fn update(
        &mut self,
        pos_changed: bool,
        delta_ms: f32,
        seqs: &mut ModelCache,
    ) -> Option<(u16, u16)> {
        self.apply_actions(seqs);
        self.action.advance(delta_ms);
        self.heading.advance(delta_ms);
        if let Some((frame, id)) = self.action.visible_frame() {
            self.seq_id = self.action.id();
            self.frame = frame;
            self.state = AnimState::Attack;
            return Some(((id >> 16) as u16, id as u16));
        }
        if self.state == AnimState::Attack {
            self.state = AnimState::Idle;
            self.seq_id = None;
        }
        let one_shot = self.state == AnimState::Dead;
        if !one_shot {
            let want = self.movement_sequence(pos_changed);
            if want != self.seq_id {
                self.seq_id = want;
                self.frame = 0;
                self.frame_cycles = 0.0;
                self.finished = false;
            }
        }
        let seq_id = self.seq_id?;
        let Some(seq) = seqs.seq(seq_id) else {
            self.state = AnimState::Idle;
            self.seq_id = None;
            return None;
        };
        if !self.finished {
            // advance in 20 ms cycles, spanning multiple frames per tick
            let mut cycles = delta_ms / 20.0;
            while cycles > 0.0 && !self.finished {
                let len = seq
                    .frame_lengths
                    .get(self.frame)
                    .copied()
                    .unwrap_or(1)
                    .max(1) as f32;
                let step = cycles.min(len - self.frame_cycles);
                self.frame_cycles += step;
                cycles -= step;
                if self.frame_cycles >= len {
                    self.frame_cycles = 0.0;
                    if self.frame + 1 < seq.frame_ids.len() {
                        self.frame += 1;
                    } else if one_shot {
                        self.finished = true;
                    } else {
                        self.frame = 0; // loop
                    }
                }
            }
        }
        let id = *seq.frame_ids.get(self.frame)?;
        if one_shot && self.finished {
            self.state = AnimState::Idle;
            self.seq_id = None;
        }
        Some(((id >> 16) as u16, (id & 0xFFFF) as u16))
    }
}

// ---- the right-click context menu (Java-client styling, #57) --------------

/// What picking a menu entry does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    Walk(u16, u16),
    Attack(u16),
    Talk(u16),
    CapeShop(u16),
    Pickpocket(u16),
    Pickup(u16, u16, u16),
    Examine(String),
    Tab(&'static str),
    /// Interact with the world object on that tile (same path as a
    /// left-click on it).
    Object(u16, u16),
    /// An inventory item action by slot.
    InvItem(u8, u8),
    /// Start using the item in that slot on another item.
    UseItem(u8),
    Cancel,
}

/// The interactive thing under the cursor (issue #92).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverKind {
    Default,
    Attack,
    Talk,
    Pickup,
    Object,
}

/// One "Action Target" line of the menu.
#[derive(Debug, Clone)]
pub struct MenuEntry {
    pub action_label: &'static str,
    pub target: String,
    pub action: MenuAction,
}

/// An open context menu at the cursor.
#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub x: i32,
    pub y: i32,
    pub entries: Vec<MenuEntry>,
}

impl ContextMenu {
    const WIDTH: i32 = 190;
    const HEADER: i32 = 28;
    const ROW: i32 = 18;

    fn rect(&self, screen_w: i32, screen_h: i32) -> (i32, i32, i32, i32) {
        let w = Self::WIDTH;
        let h = Self::HEADER + self.entries.len() as i32 * Self::ROW + 6;
        let x = self.x.min(screen_w - w - 2).max(0);
        let y = self.y.min(screen_h - h - 2).max(0);
        (x, y, w, h)
    }
}

/// Shared geometry for painting and picking the equipment and inventory cells.
struct PackLayout {
    x: i32,
    y: i32,
    cell_h: i32,
    width: i32,
}

impl PackLayout {
    const WIDTH: i32 = 250;
    const CELL_W: i32 = 44;
    const EQUIP_COLS: i32 = 5;
    const INV_COLS: i32 = 4;
    const INV_ROWS: i32 = 7;
    const HEADER: i32 = 24;
    const PAD: i32 = 8;

    fn new(screen_w: i32, screen_h: i32) -> Self {
        // Leave the minimap (including its caption) and the bottom tabs clear.
        let y = MINIMAP_TOP + MINIMAP_SIZE + 16;
        let bottom = screen_h - GameState::TAB_STRIP_H - 12;
        let available = bottom - y - 2 * Self::HEADER - Self::PAD;
        let cell_h = (available / (1 + Self::INV_ROWS)).clamp(24, Self::CELL_W);
        Self {
            x: screen_w - Self::WIDTH - Self::PAD,
            width: Self::WIDTH,
            y,
            cell_h,
        }
    }

    fn height(&self) -> i32 {
        2 * Self::HEADER + (1 + Self::INV_ROWS) * self.cell_h + Self::PAD
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height()).contains(&y)
    }

    fn cells_x(&self) -> i32 {
        self.x + Self::PAD
    }

    fn cell_width(&self, cols: i32) -> i32 {
        ((self.width - 2 * Self::PAD) / cols).min(Self::CELL_W)
    }

    fn equipment_y(&self) -> i32 {
        self.y + Self::HEADER
    }

    fn inventory_y(&self) -> i32 {
        self.equipment_y() + self.cell_h + Self::HEADER
    }

    fn slot_at(&self, sx: i32, sy: i32, top: i32, cols: i32, rows: i32) -> Option<u8> {
        let dx = sx - self.cells_x();
        let dy = sy - top;
        let cell_w = self.cell_width(cols);
        if !(0..cols * cell_w).contains(&dx) || !(0..rows * self.cell_h).contains(&dy) {
            return None;
        }
        Some((dy / self.cell_h * cols + dx / cell_w) as u8)
    }
}

/// Removes the `<col=......>` / `</col>` colour tags the server sends in
/// messages: the chat box draws plain text, so tags would show as garbage.
pub fn strip_colour_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let tag_len = if tail.starts_with("</col>") {
            Some(6)
        } else if tail.starts_with("<col=") {
            tail.find('>').map(|i| i + 1)
        } else {
            None
        };
        match tag_len {
            Some(len) => rest = &tail[len..],
            None => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

struct OtherPlayer {
    view: rs2009_protocol::packets::NearbyPlayer,
    anim: EntityAnim,
}

/// Everything the playing screen needs.
pub struct GameState {
    tears_view: Option<rs2009_protocol::packets::TearsView>,
    golem_view: rs2009_protocol::packets::GolemView,
    digsite_view: rs2009_protocol::packets::DigsiteView,
    barbarian_training_view: rs2009_protocol::adventures::barbarian_training::View,
    rag_and_bone_man_view: rs2009_protocol::adventures::rag_and_bone_man::View,
    tribal_totem_view: rs2009_protocol::adventures::tribal_totem::View,
    curse_of_zaros_view: rs2009_protocol::packets::CurseOfZarosView,
    pub options: rs2009_protocol::options::Options,
    emote_page: usize,
    pub(crate) tutorial_step: Option<u8>,
    pub(crate) design: Option<CharacterDesign>,
    pub(crate) setup: crate::setup::Setup,
    pub camera: Camera,
    /// GPU mode: the 3D camera + world rendering (ADR 001).
    pub cam3: Camera3,
    pub mode3d: bool,
    /// Region anchor of the uploaded terrain mesh, to rebuild on region
    /// change only (mirrors the period clients' static region meshes).
    pub terrain_anchor: Option<(i32, i32, u8)>,
    /// Anchor of the uploaded static-object mesh (l-file locs).
    pub objects_anchor: Option<(i32, i32, u8)>,
    /// Real cache models: locs, npcs, animation sequences and skeletons.
    pub models: ModelCache,
    /// The real 530 interface layouts (issue #56).
    pub ifaces: crate::ifaces::InterfaceStore,
    fixed_frame: fixed::Frame,
    /// The real 530 sprite packs — title art, bank/shop frames, tab icons
    /// (issue #57).
    pub sprites: crate::sprites::SpriteCache,
    item_icons: crate::item_icons::ItemIcons,
    /// The right-click context menu (Java-client styling, issue #57).
    pub menu: Option<ContextMenu>,
    /// Client-frame delta (ms), fed to the animation players each redraw.
    pub frame_delta_ms: f32,
    /// Per-entity animation state (npc index -> player).
    pub npc_anims: HashMap<u16, EntityAnim>,
    npc_actors: crate::action_sequence::NpcActors,
    npc_corpses: HashMap<u16, NpcCorpse>,
    /// The local player's animation player.
    pub player_anim: EntityAnim,
    cape_emote: Option<capes::Emote>,
    pub map: WorldMap,
    pub(crate) atlas: Option<atlas::Atlas>,
    pub player: LocalPlayer,
    /// The 24-skill book, kept live from the server's skill packets.
    pub skills: [SkillState; 24],
    /// The first packet for each skill establishes the saved baseline.
    skill_received: [bool; 24],
    /// Open panels for the #90 tabs (skills, equipment stats, price, notes).
    pub skills_open: bool,
    pub equipment_open: bool,
    pub(crate) extra_tab: Option<u8>,
    pub(crate) run_enabled: bool,
    magic: magic::Panel,
    pub combat_settings: rs2009_protocol::packets::CombatSettings,
    pub price_open: bool,
    pub notes_open: bool,
    /// Client-side notepad text.
    pub notes: String,
    /// The level-up banner: (skill id, new level) and its remaining time.
    pub level_up: Option<(u8, u8)>,
    pub level_up_ms: f32,
    /// Cursor position (for the skill tooltip).
    pub mouse: (f32, f32),
    pub npcs: HashMap<u16, NpcView>,
    npc_hits: HashMap<u16, Vec<(rs2009_protocol::packets::NpcHit, std::time::Instant)>>,
    npc_hit_serials: HashMap<u16, u64>,
    pub ground_items: Vec<GroundItemView>,
    /// Interactive objects (trees, rocks, fishing spots) by tile.
    pub objects: Vec<ObjectView>,
    /// Backpack contents (slot, id, amount, name).
    pub inventory: Vec<InvItemView>,
    pub(crate) original_inventory: bool,
    /// Item selected with "Use", waiting for its target slot (Herblore).
    pub using_item: Option<u8>,
    /// Worn equipment (slot, id, amount, name).
    pub equipment: Vec<InvItemView>,
    /// Bank contents (B toggles the panel).
    pub bank: Vec<InvItemView>,
    /// The open NPC dialogue (quest conversation), if any.
    pub dialogue: Option<DialogueView>,
    /// The open shop: (npc_index, entries).
    pub shop: Option<(u16, Vec<ShopEntryView>)>,
    /// The incoming trade request (requester name).
    pub trade_request: Option<String>,
    /// The open trade screen.
    pub trade: Option<TradeView>,
    quests_diary: diary::Panel,
    pub quests: Vec<QuestView>,
    /// Whether the inventory panel is visible (I toggles).
    pub inv_open: bool,
    /// Whether the bank panel is visible (B toggles).
    pub(crate) bank_ui: bank::Panel,
    pub bank_open: bool,
    /// Whether the quest journal is visible (Q toggles).
    pub quest_open: bool,
    /// Whether the jukebox is visible (J toggles).
    pub music_open: bool,
    pub(crate) jukebox: jukebox::Panel,
    others: std::collections::BTreeMap<String, OtherPlayer>,
    speech: HashMap<String, (String, f32)>,
    pub(crate) exchange: exchange::Panel,
    social: social::Panel,
    pub chat: ChatHistory,
    pub chat_input: String,
    pub chat_open: bool,
    pub run_energy: u8,
    /// Darkness overlay in a dark zone (#110): 0 clear, 96 darkness,
    /// 97 dim, 98 medium.
    pub overlay: u8,
    pub click_marker: Option<(u16, u16)>,
    pub fps: u32,
    pub(crate) show_debug: bool,
    pub world_name: String,
    pub username: String,
}

impl GameState {
    pub fn new(cache_dir: Option<&std::path::Path>, world_name: String, username: String) -> Self {
        let mut camera = Camera::default();
        camera.center_x = 3222.0;
        camera.center_y = 3218.0;
        let ifaces = crate::ifaces::InterfaceStore::open(cache_dir);
        Self {
            tears_view: None,
            golem_view: Default::default(),
            digsite_view: Default::default(),
            barbarian_training_view: Default::default(),
            rag_and_bone_man_view: Default::default(),
            tribal_totem_view: Default::default(),
            curse_of_zaros_view: Default::default(),
            tutorial_step: None,
            design: None,
            setup: Default::default(),
            camera,
            cam3: Camera3::default(),
            mode3d: false,
            terrain_anchor: None,
            objects_anchor: None,
            models: ModelCache::new(cache_dir),
            fixed_frame: fixed::Frame::new(ifaces.group(548).unwrap_or_default()),
            ifaces,
            sprites: crate::sprites::SpriteCache::new(cache_dir),
            item_icons: crate::item_icons::ItemIcons::new(cache_dir),
            menu: None,
            frame_delta_ms: 16.0,
            npc_anims: HashMap::new(),
            npc_actors: Default::default(),
            npc_corpses: HashMap::new(),
            player_anim: EntityAnim::player(),
            cape_emote: None,
            map: WorldMap::open(cache_dir),
            atlas: None,
            player: LocalPlayer::default(),
            skills: crate::skills::default_skills(),
            skill_received: [false; 24],
            skills_open: false,
            equipment_open: false,
            extra_tab: None,
            run_enabled: false,
            magic: Default::default(),
            combat_settings: Default::default(),
            price_open: false,
            notes_open: false,
            notes: String::new(),
            level_up: None,
            level_up_ms: 0.0,
            mouse: (0.0, 0.0),
            npcs: HashMap::new(),
            npc_hits: HashMap::new(),
            npc_hit_serials: HashMap::new(),
            ground_items: Vec::new(),
            objects: Vec::new(),
            inventory: Vec::new(),
            original_inventory: false,
            using_item: None,
            equipment: Vec::new(),
            bank: Vec::new(),
            dialogue: None,
            shop: None,
            trade_request: None,
            trade: None,
            quests: Vec::new(),
            quests_diary: Default::default(),
            inv_open: true,
            options: Default::default(),
            emote_page: 0,
            bank_ui: Default::default(),
            bank_open: false,
            quest_open: false,
            music_open: false,
            jukebox: jukebox::Panel::new(cache_dir),
            others: Default::default(),
            speech: HashMap::new(),
            exchange: Default::default(),
            social: Default::default(),
            chat: ChatHistory::default(),
            chat_input: String::new(),
            chat_open: false,
            run_energy: 100,
            overlay: 0,
            click_marker: None,
            fps: 0,
            show_debug: false,
            world_name,
            username,
        }
    }

    /// The banner and both audio paths share the same login and XP checks.
    pub(crate) fn level_gain(&self, event: &SessionEvent) -> Option<(u8, u8)> {
        let SessionEvent::Skill { skill, xp, .. } = *event else {
            return None;
        };
        let index = usize::from(skill);
        if !*self.skill_received.get(index)? {
            return None;
        }
        self.skills[index]
            .gained_level(xp)
            .map(|level| (skill, level))
    }

    /// Applies a network event to the state.
    pub fn handle_event(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::Exchange(event) => self.exchange_event(event),
            SessionEvent::Social(event) => self.social_event(event),
            SessionEvent::Nearby(players) => {
                let mut previous = std::mem::take(&mut self.others);
                for view in players {
                    let mut anim = previous
                        .remove(&view.name)
                        .map(|p| p.anim)
                        .unwrap_or_else(EntityAnim::player);
                    anim.record_position(view.x, view.y, view.plane, false);
                    self.others
                        .insert(view.name.clone(), OtherPlayer { view, anim });
                }
                for name in previous.keys() {
                    self.speech.remove(name);
                }
            }
            SessionEvent::Speech(name, text) => {
                self.chat.speech(
                    if name.is_empty() {
                        &self.username
                    } else {
                        &name
                    },
                    &text,
                );
                self.speech.insert(name, (strip_colour_tags(&text), 3000.0));
            }
            SessionEvent::PositionalEffect(_) => {}
            SessionEvent::PlayerSequence(sequence) | SessionEvent::SpellAnimation(sequence) => {
                self.player_anim
                    .play_action_with_cache(sequence, 0, &mut self.models);
            }
            SessionEvent::SpellSequence(action) => {
                self.player_anim
                    .play_action_with_cache(action.sequence, 0, &mut self.models);
            }
            SessionEvent::PlayerSequenceDelayed(sequence, delay) => {
                self.player_anim
                    .play_action_with_cache(sequence, delay, &mut self.models);
            }
            SessionEvent::RemoteSequence(name, sequence) => {
                if let Some(player) = self.others.get_mut(&name) {
                    player
                        .anim
                        .play_action_with_cache(sequence, 0, &mut self.models);
                }
            }
            SessionEvent::RemoteSequenceDelayed(name, sequence, delay) => {
                if let Some(player) = self.others.get_mut(&name) {
                    player
                        .anim
                        .play_action_with_cache(sequence, delay, &mut self.models);
                }
            }
            SessionEvent::Options(options) => self.apply_options(options),
            SessionEvent::Music(ids) => self.jukebox.sync(ids),
            SessionEvent::Intro { step, design } => {
                if let Some(d) = design {
                    self.options.one_button = d.one_button;
                }
                self.tutorial_step = step;
                self.design = design;
            }
            SessionEvent::LoginOk { message, .. } => {
                self.reset_npcs();
                self.push_chat(&message);
            }
            SessionEvent::Message(text) => self.chat.message(&text),
            SessionEvent::RunEnergy(e) => self.run_energy = e,
            SessionEvent::Spellbook(book) => self.magic = magic::Panel::new(book),
            SessionEvent::CombatSettings(settings) => self.combat_settings = settings,
            SessionEvent::GolemView(view) => self.golem_view = view,
            SessionEvent::DigsiteView(view) => self.digsite_view = view,
            SessionEvent::BarbarianTrainingView(view) => self.barbarian_training_view = view,
            SessionEvent::RagAndBoneManView(view) => self.rag_and_bone_man_view = view,
            SessionEvent::TribalTotemView(view) => self.tribal_totem_view = view,
            SessionEvent::CurseOfZarosView(view) => self.curse_of_zaros_view = view,
            SessionEvent::TearsView(view) => self.tears_view = view.active.then_some(view),
            SessionEvent::Overlay(id) => self.overlay = id,
            SessionEvent::Skill { skill, level, xp } => {
                let milestone = self.level_gain(&event);
                if let Some(state) = self.skills.get_mut(skill as usize) {
                    self.skill_received[skill as usize] = true;
                    state.level = level;
                    state.xp = xp;
                    if milestone.is_some() {
                        self.level_up = milestone;
                        self.level_up_ms = 3500.0;
                    }
                }
                if skill == 0 {
                    self.player.attack_level = level;
                } else if skill == 3 {
                    self.player.hitpoints_level = level;
                }
            }
            SessionEvent::Region { x, y, plane } => {
                self.player_anim.record_position(x, y, plane, false);
                self.player_anim.reset_position(x, y, plane);
                self.player.x = x;
                self.player.y = y;
                self.player.plane = plane;
                self.camera.center_x = x as f32;
                self.camera.center_y = y as f32;
            }
            SessionEvent::PlayerPos { x, y, plane } => {
                use rs2009_protocol::construction::private_region;
                if private_region(x, y) != private_region(self.player.x, self.player.y) {
                    self.camera.center_x = f32::from(x);
                    self.camera.center_y = f32::from(y);
                }
                self.player_anim.record_position(
                    x,
                    y,
                    plane,
                    self.run_enabled && self.run_energy > 0,
                );
                self.player.x = x;
                self.player.y = y;
                self.player.plane = plane;
            }
            SessionEvent::NpcList(npcs) => {
                let departed: Vec<_> = self
                    .npcs
                    .keys()
                    .copied()
                    .filter(|index| !npcs.iter().any(|npc| npc.index == *index))
                    .collect();
                for index in departed {
                    self.remove_npc(index);
                }
                for npc in npcs {
                    self.observe_npc(npc);
                }
            }
            SessionEvent::NpcHit(hit) => {
                let previous = self.npc_actors.life(hit.index);
                if self
                    .npcs
                    .get(&hit.index)
                    .is_some_and(|view| view.plane == hit.plane)
                    && hit.plane == self.player.plane
                    && hit.x.abs_diff(self.player.x) <= 48
                    && hit.y.abs_diff(self.player.y) <= 48
                    && !self
                        .npc_hit_serials
                        .get(&hit.index)
                        .is_some_and(|&serial| serial >= hit.serial)
                    && self
                        .npc_actors
                        .request(rs2009_protocol::packets::NpcSequence {
                            index: hit.index,
                            npc_id: hit.npc_id,
                            generation: hit.generation,
                            sequence: u16::MAX,
                            delay: 0,
                            x: hit.x,
                            y: hit.y,
                            plane: hit.plane,
                            death: false,
                        })
                        .is_some()
                {
                    if previous.is_some_and(|life| life.generation != hit.generation) {
                        self.npc_anims.remove(&hit.index);
                        self.npc_corpses.remove(&hit.index);
                        self.npc_hits.remove(&hit.index);
                    }
                    self.npc_hit_serials.insert(hit.index, hit.serial);
                    let hits = self.npc_hits.entry(hit.index).or_default();
                    hits.retain(|(_, at)| at.elapsed().as_millis() < 1200);
                    hits.push((hit, std::time::Instant::now()));
                }
            }
            SessionEvent::NpcUpdate(npc) => self.observe_npc(npc),
            SessionEvent::NpcRemove(index) => self.remove_npc(index),
            SessionEvent::NpcSequence(packet) => {
                let previous = self.npc_actors.life(packet.index);
                if let Some(life) = self.npc_actors.request(packet) {
                    if previous.is_some_and(|old| old != life) {
                        self.npc_anims.remove(&packet.index);
                        self.npc_corpses.remove(&packet.index);
                        self.npc_hits.remove(&packet.index);
                    }
                    let anim = self
                        .npc_anims
                        .entry(packet.index)
                        .or_insert_with(|| EntityAnim::for_npc(packet.npc_id, &mut self.models));
                    anim.record_position(packet.x, packet.y, packet.plane, false);
                    if anim.play_action_with_cache(packet.sequence, packet.delay, &mut self.models)
                    {
                        self.npc_actors
                            .death(life, packet.death && packet.sequence != u16::MAX);
                        if packet.death && packet.sequence != u16::MAX {
                            anim.reset_position(packet.x, packet.y, packet.plane);
                            let mut view = self.npcs[&packet.index];
                            view.x = packet.x;
                            view.y = packet.y;
                            view.plane = packet.plane;
                            self.npc_corpses.entry(packet.index).or_insert(NpcCorpse {
                                life,
                                view,
                                remaining_ms: crate::action_sequence::NPC_DEATH_MAX_MS,
                            });
                        } else {
                            self.npc_corpses.remove(&packet.index);
                        }
                    }
                }
            }
            SessionEvent::GroundItemList(items) => {
                self.ground_items = items;
            }
            SessionEvent::GroundItemSpawn(item) => {
                self.ground_items.push(item);
            }
            SessionEvent::GroundItemRemove { x, y, item_id } => {
                self.ground_items
                    .retain(|i| !(i.x == x && i.y == y && i.item_id == item_id));
            }
            SessionEvent::Inventory(items) => {
                self.inventory = items;
            }
            SessionEvent::Equipment(items) => {
                self.equipment = items;
            }
            SessionEvent::BankStatus(status) => self.bank_status(status),
            SessionEvent::OpenBank => {
                self.bank_open = true;
                self.inv_open = true;
                self.shop = None;
                self.extra_tab = None;
            }
            SessionEvent::Bank(items) => {
                self.bank = items;
            }
            SessionEvent::Dialogue(view) => {
                self.dialogue = (!view.name.is_empty()).then_some(view);
                if self.dialogue.is_some() {
                    self.quest_open = false;
                }
            }
            SessionEvent::Shop { npc_index, entries } => {
                self.shop = Some((npc_index, entries));
                self.dialogue = None; // the shop replaces the conversation
            }
            SessionEvent::TradeRequest(from) => {
                self.trade_request = Some(from);
            }
            SessionEvent::Trade(view) => {
                self.trade_request = None;
                self.trade = Some(view);
                self.shop = None;
                self.dialogue = None;
            }
            SessionEvent::TradeClose => {
                self.trade = None;
            }
            SessionEvent::Diaries(areas) => self.quests_diary.areas = areas,
            SessionEvent::QuestList(quests) => {
                self.quests = quests;
                self.quests_diary.offset = self.quests_diary.offset.min(self.last_quest_page());
                if !self
                    .quests
                    .iter()
                    .any(|q| Some(q.quest) == self.quests_diary.selection)
                {
                    self.quests_diary.selection = None;
                }
            }
            SessionEvent::ObjectList(objects) => {
                self.objects_anchor = None;
                self.objects = objects;
            }
            SessionEvent::ObjectUpdate(obj) => {
                if let Some(slot) = self
                    .objects
                    .iter_mut()
                    .find(|o| o.x == obj.x && o.y == obj.y && o.plane == obj.plane)
                {
                    *slot = obj;
                } else {
                    self.objects.push(obj);
                }
            }
            SessionEvent::Disconnected(_) => self.reset_npcs(),
            SessionEvent::LoginFailed(_) | SessionEvent::Connected => {}
        }
    }

    fn reset_npcs(&mut self) {
        self.tears_view = None;
        self.golem_view = Default::default();
        self.digsite_view = Default::default();
        self.barbarian_training_view = Default::default();
        self.tribal_totem_view = Default::default();
        self.rag_and_bone_man_view = Default::default();
        self.curse_of_zaros_view = Default::default();
        self.npc_hits.clear();
        self.npc_hit_serials.clear();
        self.npcs.clear();
        self.npc_anims.clear();
        self.npc_corpses.clear();
        self.npc_actors = Default::default();
    }

    fn visible_npc_hits(&self, index: u16) -> impl Iterator<Item = (u8, u8)> + '_ {
        self.npc_hits
            .get(&index)
            .into_iter()
            .flatten()
            .filter(|(_, at)| at.elapsed().as_millis() < 1200)
            .flat_map(|(hit, _)| std::iter::once(hit.primary).chain(hit.secondary))
    }

    fn remove_npc(&mut self, index: u16) {
        self.npc_hits.remove(&index);
        self.npcs.remove(&index);
        self.npc_actors.remove(index);
        if !self.npc_corpses.contains_key(&index) {
            self.npc_anims.remove(&index);
        }
    }

    fn observe_npc(&mut self, npc: NpcView) {
        if !self
            .npcs
            .get(&npc.index)
            .is_some_and(|old| old.npc_id == npc.npc_id)
        {
            self.npc_hits.remove(&npc.index);
            self.npc_anims.remove(&npc.index);
            self.npc_corpses.remove(&npc.index);
        }
        self.npc_actors.observe(npc);
        if !self.npc_corpses.contains_key(&npc.index) {
            self.npc_anims
                .entry(npc.index)
                .or_insert_with(|| EntityAnim::for_npc(npc.npc_id, &mut self.models))
                .record_position(npc.x, npc.y, npc.plane, false);
        }
        self.npcs.insert(npc.index, npc);
    }

    pub fn push_chat(&mut self, line: &str) {
        self.chat.push(chat::Channel::Game, line);
    }

    /// Types one character into the chat input (when open).
    pub fn type_char(&mut self, ch: char) {
        if self.chat_open && self.chat_input.len() < 80 {
            self.chat_input.push(ch);
        } else if self.notes_open && !self.chat_open && self.notes.len() < 4000 {
            self.notes.push(ch);
        }
    }

    pub fn notes_newline(&mut self) {
        if self.notes_open && !self.chat_open && self.notes.len() < 4000 {
            self.notes.push('\n');
        }
    }

    pub fn backspace(&mut self) {
        if self.chat_open {
            self.chat_input.pop();
        } else if self.notes_open {
            self.notes.pop();
        }
    }

    /// Confirms the chat input: returns the Chat command (or None for a
    /// local echo-only line).
    pub fn submit_chat(&mut self) -> Option<Command> {
        self.chat_open = false;
        let text = std::mem::take(&mut self.chat_input);
        if text.trim().is_empty() {
            return None;
        }
        Some(Command::Chat(text))
    }

    /// Left-click: walk, attack an NPC, or pick up a ground item.
    pub fn click(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
        shift: bool,
    ) -> Option<Command> {
        self.magic.target = None;
        if self.using_item.take().is_some() {
            return self
                .object_at(screen_w, screen_h, sx, sy)
                .map(|obj| Command::ObjectAction { x: obj.x, y: obj.y });
        }
        if let Some(index) = self.npc_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            // talkable NPCs open a conversation instead of a fight
            let talkable = self
                .npcs
                .get(&index)
                .map(|n| n.talkable != 0)
                .unwrap_or(false);
            return Some(if talkable || shift {
                Command::NpcTalk(index)
            } else {
                Command::AttackNpc(index)
            });
        }
        if let Some(item) = self.ground_item_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            return Some(Command::Pickup {
                x: item.x,
                y: item.y,
                item_id: item.item_id,
            });
        }
        if let Some(obj) = self.object_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            return Some(Command::ObjectAction { x: obj.x, y: obj.y });
        }
        let Some((tx, ty)) = self.unproject_tile(screen_w, screen_h, sx, sy) else {
            // 3D: the ray missed the ground (sky / over the horizon)
            return None;
        };
        if self.map.blocked(tx, ty, self.player.plane) {
            self.push_chat("You can't walk there.");
            return None;
        }
        self.click_marker = Some((tx, ty));
        Some(Command::Walk {
            x: tx,
            y: ty,
            run: shift || self.run_enabled,
        })
    }

    /// Screen-space radius of entity hit-tests in 3D mode: at the default
    /// distance one tile is ~70 px, so 24 px covers a ground marker diamond.
    const HIT_RADIUS_3D: f32 = 24.0;

    /// Projects the center of a tile to screen pixels for hit-tests,
    /// dispatching between the 2D minimap camera and the 3D orbit camera
    /// (`mode3d`). Off-screen 3D entities project to a far-away sentinel so
    /// distance checks fail naturally.
    pub fn project(&mut self, screen_w: f32, screen_h: f32, x: u16, y: u16) -> (f32, f32) {
        if !self.mode3d {
            return self.camera.world_to_screen(screen_w, screen_h, x, y);
        }
        let ground = self.map.corner_height(x, y, self.player.plane);
        match self.cam3.world_to_screen(
            screen_w,
            screen_h,
            [x as f32 + 0.5, ground + 0.05, y as f32 + 0.5],
        ) {
            Some((sx, sy)) => (sx, sy),
            None => (-10000.0, -10000.0),
        }
    }

    /// The tile under a screen point (2D inverse projection, or the 3D
    /// ray-ground intersection). `None` when the 3D ray misses the ground.
    pub fn unproject_tile(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
    ) -> Option<(u16, u16)> {
        if !self.mode3d {
            return Some(self.camera.screen_to_world(screen_w, screen_h, sx, sy));
        }
        // Refine the ray intersection against the same triangles used to draw the ground.
        let mut hit =
            self.cam3
                .screen_to_ground(screen_w, screen_h, sx, sy, self.cam3.target[1])?;
        if self.map.has_cache() {
            for _ in 0..5 {
                let ground = self.map.surface_height(hit[0], hit[2], self.player.plane);
                if (hit[1] - ground).abs() < 0.005 {
                    break;
                }
                hit = self
                    .cam3
                    .screen_to_ground(screen_w, screen_h, sx, sy, ground)?;
            }
        }
        Some((
            (hit[0].floor().clamp(0.0, 30000.0)) as u16,
            (hit[2].floor().clamp(0.0, 30000.0)) as u16,
        ))
    }

    /// NPC hit test: the closest NPC whose tile contains the point.
    fn npc_at(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> Option<u16> {
        let plane = self.player.plane;
        let candidates: Vec<(u16, u16, u16)> = self
            .npcs
            .values()
            .filter(|n| n.plane == plane)
            .map(|n| (n.index, n.x, n.y))
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D
        } else {
            self.camera.zoom * 0.7
        };
        let mut best: Option<(u16, f32)> = None;
        for (index, x, y) in candidates {
            let (nx, ny) = self.project(screen_w, screen_h, x, y);
            let dist_sq = (nx - sx) * (nx - sx) + (ny - sy) * (ny - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((index, dist_sq));
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Ground-item hit test: the closest item tile under the cursor.
    fn ground_item_at(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
    ) -> Option<GroundItemView> {
        let plane = self.player.plane;
        let candidates: Vec<GroundItemView> = self
            .ground_items
            .iter()
            .copied()
            .filter(|i| i.plane == plane)
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D * 0.85
        } else {
            self.camera.zoom * 0.6
        };
        let mut best: Option<(GroundItemView, f32)> = None;
        for item in candidates {
            let (ix, iy) = self.project(screen_w, screen_h, item.x, item.y);
            let dist_sq = (ix - sx) * (ix - sx) + (iy - sy) * (iy - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((item, dist_sq));
                }
            }
        }
        best.map(|(item, _)| item)
    }

    /// Interactive-object hit test (depleted objects are skipped so clicks
    /// fall through to walking).
    fn object_at(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> Option<ObjectView> {
        let plane = self.player.plane;
        let candidates: Vec<ObjectView> = self
            .objects
            .iter()
            .copied()
            .filter(|o| o.plane == plane && (o.depleted == 0 || is_door(o.obj_id)))
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D
        } else {
            self.camera.zoom * 0.7
        };
        let mut best: Option<(ObjectView, f32)> = None;
        for obj in candidates {
            let (ox, oy) = self.project(screen_w, screen_h, obj.x, obj.y);
            let dist_sq = (ox - sx) * (ox - sx) + (oy - sy) * (oy - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((obj, dist_sq));
                }
            }
        }
        best.map(|(obj, _)| obj)
    }

    // ---- item panels (inventory + equipment) --------------------------------

    /// Handles a click on the item panel: left click equips a pack item (or
    /// takes an equipped item off), right click drops a pack item. Returns
    /// None when the click misses the panel so the caller can fall through
    /// to the world click.
    pub fn click_panel(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
        right_click: bool,
    ) -> Option<Command> {
        if right_click || self.bank_open || self.shop.is_some() || self.trade.is_some() {
            self.magic.target = None;
        }
        // 0) trade screens are modal: request prompt first, then the trade
        if self.trade_request.is_some() {
            return self.click_trade_request(screen_w, sx, sy);
        }
        if self.trade.is_some() {
            if let Some(cmd) = self.click_trade(screen_w, sx, sy) {
                return Some(cmd);
            }
            // The pack stays clickable while trading; other world clicks do not.
            let pack = self.pack_layout(screen_w as i32, screen_h as i32);
            if !pack.contains(sx as i32, sy as i32) {
                return None;
            }
        }
        // 1) the dialogue box takes precedence (bottom centre)
        if self.dialogue.is_some() {
            return self.click_dialogue(screen_w, screen_h, sx, sy, right_click);
        }
        // 2) the shop panel
        if self.shop.is_some() {
            if let Some(cmd) = self.click_shop(screen_w, sx, sy) {
                return Some(cmd);
            }
            return None;
        }
        // 3) the bank panel
        if self.bank_open {
            if let Some(cmd) = self.click_bank(screen_w, sx, sy, right_click) {
                return Some(cmd);
            }
        }
        // The journal consumes both navigation and claim clicks in app.rs.
        // 4b) the #90 panels: clicks stay in the panel, not the world
        let panels = [
            (self.skills_open, Self::skills_rect(screen_w as i32)),
            (self.equipment_open, Self::equipment_rect(screen_w as i32)),
            (self.price_open, Self::price_rect(screen_w as i32)),
            (self.notes_open, Self::notes_rect(screen_w as i32)),
        ];
        let (sx, sy) = (sx as i32, sy as i32);
        for (open, (x, y, w, h)) in panels {
            if open && (x..x + w).contains(&sx) && (y..y + h).contains(&sy) {
                return None;
            }
        }
        if !self.inv_open {
            return None;
        }
        let pack = self.pack_layout(screen_w as i32, screen_h as i32);
        if let Some(slot) = pack.slot_at(sx, sy, pack.equipment_y(), PackLayout::EQUIP_COLS, 1) {
            if right_click || !self.equipment.iter().any(|item| item.slot == slot) {
                return None;
            }
            return Some(Command::ItemAction {
                slot,
                action: item_action::UNEQUIP,
            });
        }
        let slot = pack.slot_at(
            sx,
            sy,
            pack.inventory_y(),
            PackLayout::INV_COLS,
            PackLayout::INV_ROWS,
        )?;
        let item = self.inventory.iter().find(|item| item.slot == slot)?;
        // trade open: clicks offer the whole stack
        if self.trade.is_some() {
            return Some(Command::TradeAction {
                action: trade_action::OFFER,
                index: item.slot,
                amount: item.amount,
            });
        }
        // bank open: clicks deposit instead of equipping
        if self.bank_open {
            return Some(Command::BankAction {
                slot: item.slot,
                action: if right_click {
                    bank_action::DEPOSIT_ONE
                } else {
                    bank_action::DEPOSIT_ALL
                },
            });
        }
        // shop open: clicks sell one of the item instead of equipping
        if let Some((npc_index, _)) = &self.shop {
            let npc = *npc_index;
            return Some(Command::ShopAction {
                npc_index: npc,
                item: item.item_id,
                amount: 1,
                buy: false,
            });
        }
        if let Some(spell) = self.magic.target.take() {
            return Some(Command::Chat(format!(
                "::spell {} {}:{}",
                spell,
                item.slot + 1,
                item.item_id
            )));
        }
        // an item selected with "Use": this click is its target (Herblore)
        if let Some(used) = self.using_item.take() {
            if used == item.slot {
                return None;
            }
            return Some(Command::UseItem {
                used,
                target: item.slot,
            });
        }
        if self.original_inventory && self.item_icons.has_cache() {
            let item = item.clone();
            return self.click_original_inventory(item, sx, sy, right_click);
        }
        // right-click: the item's real option menu (issue #92)
        if right_click {
            let label = item_name(item.item_id).to_string();
            let mut entries = vec![MenuEntry {
                action_label: item_action_label(item.item_id),
                target: label.clone(),
                action: MenuAction::InvItem(item.slot, item_action_for(item.item_id)),
            }];
            if !self.bank_open && self.shop.is_none() && self.trade.is_none() {
                // enchanted jewellery adds a "Rub" teleport option (#107)
                if let Some((action, verb)) = item_secondary_action(item.item_id) {
                    entries.push(MenuEntry {
                        action_label: verb,
                        target: label.clone(),
                        action: MenuAction::InvItem(item.slot, action),
                    });
                }
                entries.push(MenuEntry {
                    action_label: "Use",
                    target: label.clone(),
                    action: MenuAction::UseItem(item.slot),
                });
                entries.push(MenuEntry {
                    action_label: "Drop",
                    target: label.clone(),
                    action: MenuAction::InvItem(item.slot, item_action::DROP),
                });
            }
            let examine = item_examine(item.item_id);
            let text = if examine.is_empty() {
                format!("A {}.", label)
            } else {
                examine.to_string()
            };
            entries.push(MenuEntry {
                action_label: "Examine",
                target: label,
                action: MenuAction::Examine(text),
            });
            self.menu = Some(ContextMenu {
                x: sx,
                y: sy,
                entries,
            });
            return None; // the menu handles the rest
        }
        Some(Command::ItemAction {
            slot: item.slot,
            action: item_action_for(item.item_id),
        })
    }

    /// What interactive thing sits under the cursor (issue #92) —
    /// drives the cursor icon change (attack crosshair, talk pointer...).
    pub fn hover_kind(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> HoverKind {
        if let Some(index) = self.npc_at(screen_w, screen_h, sx, sy) {
            if let Some(view) = self.npcs.get(&index) {
                return if view.talkable != 0 {
                    HoverKind::Talk
                } else {
                    HoverKind::Attack
                };
            }
        }
        if self.ground_item_at(screen_w, screen_h, sx, sy).is_some() {
            return HoverKind::Pickup;
        }
        if self.object_at(screen_w, screen_h, sx, sy).is_some() {
            return HoverKind::Object;
        }
        HoverKind::Default
    }

    /// Builds the right-click menu for what's under the cursor (issue #57):
    /// the classic "Attack / Talk-to / Take / Walk here / Cancel" list.
    pub fn build_menu(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) {
        let mut entries = Vec::new();
        // an NPC under the cursor
        if let Some(index) = self.npc_at(screen_w, screen_h, sx, sy) {
            let view = self.npcs.get(&index).copied();
            if let Some(view) = view {
                let name = npc_name(view.npc_id).to_string();
                if view.talkable != 0 || matches!(view.npc_id, 1115..=1117 | 1125 | 1128 | 1129) {
                    entries.push(MenuEntry {
                        action_label: if rs2009_protocol::hunter::catchable(view.npc_id) {
                            "Catch"
                        } else {
                            "Talk-to"
                        },
                        target: name.clone(),
                        action: MenuAction::Talk(index),
                    });
                }
                if rs2009_protocol::capes::master(view.npc_id).is_some() {
                    entries.push(MenuEntry {
                        action_label: "Cape shop",
                        target: name.clone(),
                        action: MenuAction::CapeShop(index),
                    });
                }
                if is_pickpocketable(view.npc_id) {
                    entries.push(MenuEntry {
                        action_label: "Pickpocket",
                        target: name.clone(),
                        action: MenuAction::Pickpocket(index),
                    });
                }
                entries.push(MenuEntry {
                    action_label: "Attack",
                    target: name.clone(),
                    action: MenuAction::Attack(index),
                });
                let examine = npc_examine(view.npc_id);
                let text = if examine.is_empty() {
                    format!("A {}.", name)
                } else {
                    examine.to_string()
                };
                entries.push(MenuEntry {
                    action_label: "Examine",
                    target: name.clone(),
                    action: MenuAction::Examine(text),
                });
            }
        }
        // a ground item
        if let Some(item) = self.ground_item_at(screen_w, screen_h, sx, sy) {
            let label = item_name(item.item_id).to_string();
            entries.push(MenuEntry {
                action_label: "Take",
                target: label.clone(),
                action: MenuAction::Pickup(item.x, item.y, item.item_id),
            });
            let examine = item_examine(item.item_id);
            let text = if examine.is_empty() {
                format!("A {}.", label)
            } else {
                examine.to_string()
            };
            entries.push(MenuEntry {
                action_label: "Examine",
                target: label,
                action: MenuAction::Examine(text),
            });
        }
        // a world object (issue #92): its real verb + examine text
        if let Some(obj) = self.object_at(screen_w, screen_h, sx, sy) {
            let name = object_name(obj.obj_id).to_string();
            entries.push(MenuEntry {
                action_label: object_verb(obj.obj_id),
                target: name.clone(),
                action: MenuAction::Object(obj.x, obj.y),
            });
            entries.push(MenuEntry {
                action_label: "Examine",
                target: name,
                action: MenuAction::Examine(object_examine(obj.obj_id).to_string()),
            });
        }
        // a tile (always offered, like the Java client)
        if let Some((x, y)) = self.unproject_tile(screen_w, screen_h, sx, sy) {
            entries.push(MenuEntry {
                action_label: "Walk here",
                target: format!("{x}, {y}"),
                action: MenuAction::Walk(x, y),
            });
        }
        entries.push(MenuEntry {
            action_label: "Cancel",
            target: String::new(),
            action: MenuAction::Cancel,
        });
        self.menu = Some(ContextMenu {
            x: sx as i32,
            y: sy as i32,
            entries,
        });
    }

    /// Picks a menu entry at the click position; closes the menu either
    /// way (like the Java client). Returns the resulting command.
    pub fn menu_pick(&mut self, screen_w: i32, screen_h: i32, sx: f32, sy: f32) -> Option<Command> {
        let Some(menu) = self.menu.take() else {
            return None;
        };
        let (mx, my, mw, mh) = menu.rect(screen_w, screen_h);
        let (sx, sy) = (sx as i32, sy as i32);
        if !(mx..mx + mw).contains(&sx) || !(my + ContextMenu::HEADER..my + mh).contains(&sy) {
            return None; // clicked outside an action: just close
        }
        let row = ((sy - my - ContextMenu::HEADER) / ContextMenu::ROW) as usize;
        let Some(entry) = menu.entries.get(row) else {
            return None;
        };
        match entry.action.clone() {
            MenuAction::Walk(x, y) => {
                self.click_marker = Some((x, y));
                Some(Command::Walk {
                    x,
                    y,
                    run: self.run_enabled,
                })
            }
            MenuAction::Attack(index) => {
                self.player_anim.play_attack();
                Some(Command::AttackNpc(index))
            }
            MenuAction::Talk(index) => Some(Command::NpcTalk(index)),
            MenuAction::CapeShop(index) => Some(Command::CapeShop(index)),
            MenuAction::Pickpocket(index) => Some(Command::Pickpocket(index)),
            MenuAction::Pickup(x, y, item) => Some(Command::Pickup {
                x,
                y,
                item_id: item,
            }),
            MenuAction::Examine(text) => {
                self.push_chat(&text);
                None
            }
            MenuAction::Tab(name) => self.toggle_tab(name),
            MenuAction::Object(x, y) => {
                self.click_marker = None;
                Some(Command::ObjectAction { x, y })
            }
            MenuAction::InvItem(slot, action) => Some(Command::ItemAction { slot, action }),
            MenuAction::UseItem(slot) => {
                self.using_item = Some(slot);
                self.push_chat("Select an item to use it with.");
                None
            }
            MenuAction::Cancel => None,
        }
    }

    /// Opens the panel behind a tab, notifying the tutorial if on the island.
    pub fn toggle_tab(&mut self, tab: &str) -> Option<Command> {
        let &(_, id, _) = crate::sprites::HUD_TABS
            .iter()
            .find(|(label, ..)| *label == tab)?;
        self.magic.target = None;
        self.social.page = 0;
        self.social.setup = false;
        let open = match tab {
            "Inventory" => !self.inv_open,
            "Quests" => !self.quest_open,
            "Music" => !self.music_open,
            "Skills" => !self.skills_open,
            "Equipment" => !self.equipment_open,
            _ => self.extra_tab != Some(id),
        };
        self.inv_open = tab == "Inventory" && open;
        self.quest_open = tab == "Quests" && open;
        self.music_open = tab == "Music" && open;
        self.skills_open = tab == "Skills" && open;
        self.equipment_open = tab == "Equipment" && open;
        self.extra_tab = (open
            && !matches!(
                tab,
                "Inventory" | "Quests" | "Music" | "Skills" | "Equipment"
            ))
        .then_some(id);
        self.tutorial_step
            .map(|_| Command::TutorialInput(rs2009_protocol::packets::TutorialInput::Tab(id)))
    }

    fn tab_available(&self, id: u8) -> bool {
        use rs2009_protocol::tutorial::tab;
        let Some(step) = self.tutorial_step else {
            return true;
        };
        if step >= 71 {
            return true;
        }
        step >= match id {
            tab::OPTIONS => 1,
            tab::INVENTORY => 5,
            tab::STATS => 10,
            tab::MUSIC => 21,
            tab::EMOTES => 23,
            tab::QUESTS => 27,
            tab::EQUIPMENT => 45,
            tab::COMBAT => 49,
            tab::PRAYER => 61,
            tab::FRIENDS => 63,
            tab::IGNORE | tab::CLAN => 64,
            tab::MAGIC => 68,
            _ => u8::MAX,
        }
    }

    fn extra_tab_rect(screen_w: i32, screen_h: i32) -> [i32; 4] {
        [screen_w - 200, (screen_h - 306).max(170), 198, 250]
    }

    pub(crate) fn click_extra_tab(
        &mut self,
        width: i32,
        height: i32,
        mouse: (f32, f32),
    ) -> (bool, Option<Command>) {
        use rs2009_protocol::tutorial::tab;
        let Some(tab) = self.extra_tab else {
            return (false, None);
        };
        let rect @ [x, y, _, _] = self.side_panel_rect(width, height);
        if !crate::app::hit_rect(rect, mouse) {
            return (false, None);
        }
        let choice =
            |index: i32| crate::app::hit_rect([x + 8, y + 33 + index * 26, 182, 22], mouse);
        let command = match tab {
            tab::FRIENDS | tab::IGNORE | tab::CLAN => self.click_social(tab, rect, mouse),
            tab::EMOTES => self.click_emotes(rect, mouse),
            tab::OPTIONS => self.click_options(rect, mouse),
            tab::COMBAT if choice(0) => Some(Command::Chat("::stance accurate".into())),
            tab::COMBAT if choice(1) => Some(Command::Chat("::stance rapid".into())),
            tab::COMBAT if choice(2) => Some(Command::Chat("::stance longrange".into())),
            tab::COMBAT if choice(4) => Some(Command::Chat("::special".into())),
            tab::MAGIC => self.click_magic(rect, mouse),
            _ => None,
        };
        (true, command)
    }

    fn draw_extra_tab(&mut self, screen: &mut Screen, font: &mut Font) {
        use rs2009_protocol::tutorial::tab;
        let Some(id) = self.extra_tab else {
            return;
        };
        let rect @ [x, y, w, _] = self.side_panel_rect(screen.width as i32, screen.height as i32);
        crate::app::draw_stone_panel(screen, rect);
        self.sprites.tile_named(
            screen,
            "tradebacking",
            0,
            [x + 7, y + 7, w - 14, rect[3] - 14],
        );
        if matches!(id, tab::FRIENDS | tab::IGNORE | tab::CLAN) {
            self.draw_social(id, rect, screen, font);
            return;
        }
        let (name, buttons): (&str, &[&str]) = match id {
            tab::OPTIONS => return self.draw_options(rect, screen, font),
            tab::EMOTES => return self.draw_emotes(rect, screen, font),
            tab::MAGIC => return self.draw_magic(rect, screen, font),
            tab::COMBAT => {
                let state = self.combat_settings;
                let by = y + 33 + 4 * 26;
                let bar = if state.armed {
                    pack(14, 126, 45)
                } else {
                    pack(36, 82, 36)
                };
                screen.fill_rect(x + 8, by, w - 16, 22, pack(66, 30, 24));
                screen.fill_rect(x + 8, by, (w - 16) * i32::from(state.energy) / 100, 22, bar);
                screen.rect_outline(x + 8, by, w - 16, 22, if state.armed { GOLD } else { GRAY });
                let label = if state.armed {
                    "Armed"
                } else {
                    "Special Attack"
                };
                crate::app::draw_centered(
                    screen,
                    font,
                    x + w / 2,
                    by + 2,
                    13,
                    WHITE,
                    &format!("{label} ({}%)", state.energy),
                );
                screen.fill_rect(
                    x + 8,
                    y + 33 + state.stance as i32 * 26,
                    w - 16,
                    22,
                    pack(120, 55, 28),
                );
                ("Ranged style", &["Accurate", "Rapid", "Long range"])
            }
            tab::PRAYER => ("Prayer List", &[]),
            48 => ("Follower Details", &[]),
            _ => return,
        };
        crate::app::draw_centered(screen, font, x + w / 2, y + 11, 14, GOLD, name);
        for (i, text) in buttons.iter().enumerate() {
            let by = y + 33 + i as i32 * 26;
            screen.rect_outline(x + 8, by, w - 16, 22, GRAY);
            crate::app::draw_centered(screen, font, x + w / 2, by + 2, 13, WHITE, text);
        }
    }

    /// Draws the open context menu: black box, gold header "Choose Option",
    /// white actions with gold targets — the Java client's look.
    pub fn draw_menu(&self, screen: &mut Screen, font: &mut Font) {
        let Some(menu) = &self.menu else {
            return;
        };
        let (x, y, w, h) = menu.rect(screen.width as i32, screen.height as i32);
        screen.blend_rect(x, y, w, h, BLACK, 246);
        screen.rect_outline(x, y, w, h, BLACK);
        screen.rect_outline(x + 1, y + 1, w - 2, h - 2, GRAY);
        font.draw(
            screen,
            x + 6,
            y + 6,
            13,
            0xFF_FF_FF_FF,
            false,
            "Choose Option",
        );
        let mut ry = y + ContextMenu::HEADER;
        for entry in &menu.entries {
            if entry.target.is_empty() {
                font.draw(screen, x + 6, ry, 13, WHITE, false, entry.action_label);
            } else {
                let aw = font.width(13, entry.action_label) as i32;
                font.draw(screen, x + 6, ry, 13, WHITE, false, entry.action_label);
                let label = font.fit_prefix(13, false, &entry.target, w - 17 - aw);
                font.draw(screen, x + 6 + aw + 5, ry, 13, GOLD, false, label);
            }
            ry += ContextMenu::ROW;
        }
    }

    /// Fullscreen frame 746 uses a single row of fourteen 33x36 cells.
    pub const TAB_STRIP_H: i32 = 36;
    const TAB_W: i32 = 33;

    fn tab_strip_rect(w: i32, h: i32) -> [i32; 4] {
        [
            w - 14 * Self::TAB_W,
            h - Self::TAB_STRIP_H,
            14 * Self::TAB_W,
            Self::TAB_STRIP_H,
        ]
    }

    pub fn tab_hit(&self, w: i32, h: i32, sx: f32, sy: f32) -> Option<&'static str> {
        crate::sprites::HUD_TABS
            .iter()
            .enumerate()
            .find_map(|(index, &(label, id, _))| {
                let rect = self.tab_rect(w, h, index, id);
                (self.tab_available(id) && crate::app::hit_rect(rect, (sx, sy))).then_some(label)
            })
    }

    fn draw_tabs(&mut self, screen: &mut Screen, font: &mut Font) {
        for (i, &(label, id, icon)) in crate::sprites::HUD_TABS.iter().enumerate() {
            let rect @ [cx, y, width, height] =
                self.tab_rect(screen.width as i32, screen.height as i32, i, id);
            let stone_x = cx + (width - Self::TAB_W) / 2;
            if !self.sprites.draw_pack(screen, 1128, 0, stone_x, y) {
                crate::app::draw_stone_panel(screen, rect);
            }
            if !self.tab_available(id) {
                continue;
            }
            let active = match label {
                "Inventory" => self.inv_open,
                "Skills" => self.skills_open,
                "Quests" => self.quest_open,
                "Equipment" => self.equipment_open,
                "Music" => self.music_open,
                _ => self.extra_tab == Some(id),
            };
            if active
                || self
                    .tutorial_step
                    .and_then(rs2009_protocol::tutorial::flashing_tab)
                    == Some(id)
            {
                if !self.sprites.draw_pack(screen, 1030, 0, stone_x, y) {
                    screen.rect_outline(cx + 1, y + 1, width - 2, height - 2, GOLD);
                }
            }
            let (ix, iy) = if self.options.fixed {
                self.fixed_frame.icon_origin(id)
            } else {
                (cx, y)
            };
            if !self.sprites.draw_pack(screen, icon, 0, ix, iy) {
                // Cache-less worlds still expose their enabled actions.
                font.draw(screen, stone_x + 7, y + 9, 12, GOLD, false, &label[..3]);
            }
        }
    }

    /// The bank panel rectangle (left of the item panel).
    pub fn bank_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let w = 210;
        let h = 330;
        (screen_w - w - 266, 30, w, h)
    }

    /// The quest journal rectangle (centre left).
    pub fn quest_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        ((screen_w - 426) / 2, 28, 426, 306)
    }

    /// Quests visible in the journal panel before scrolling.
    pub const QUEST_PANEL_ROWS: usize = 12;

    /// The jukebox rectangle (right side).
    pub fn music_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        (
            screen_w - 270 - PackLayout::WIDTH - 2 * PackLayout::PAD - 4,
            18,
            270,
            316,
        )
    }
    pub const JUKEBOX_ROWS: usize = 13;

    /// The dialogue box rectangle (bottom centre) for two option rows.
    pub fn dialogue_rect(screen_w: i32, screen_h: i32) -> (i32, i32, i32, i32) {
        Self::dialogue_rect_rows(screen_w, screen_h, 2)
    }

    /// The dialogue box rectangle sized for `rows` option lines: it grows
    /// 16 px per row above two, so six-row menus (the lamp skill picker)
    /// fit inside the box.
    pub fn dialogue_rect_rows(screen_w: i32, screen_h: i32, rows: usize) -> (i32, i32, i32, i32) {
        let w = 420;
        let h = 130 + (rows.saturating_sub(2) as i32) * 16;
        (screen_w / 2 - w / 2, screen_h - h - 130, w, h)
    }

    /// Click routing for the dialogue box: option rows (or continue).
    fn dialogue_geometry(&self, w: i32, h: i32, rows: usize) -> ((i32, i32, i32, i32), i32) {
        let (x, y, width, height) = Self::dialogue_rect_rows(w, h, rows);
        if self.tutorial_step.is_some_and(|step| step > 0) {
            ((x, y - 36, width, height + 36), 90)
        } else {
            ((x, y, width, height), 54)
        }
    }

    fn click_dialogue(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
        right_click: bool,
    ) -> Option<Command> {
        let options = self
            .dialogue
            .as_ref()
            .map(|d| d.options.clone())
            .unwrap_or_default();
        let rows = options.len().max(2);
        let ((x, dy, w, h), first_row) =
            self.dialogue_geometry(screen_w as i32, screen_h as i32, rows);
        let sy = sy as i32;
        if right_click || !crate::app::hit_rect([x, dy, w, h], (sx, sy as f32)) {
            return None;
        }
        if options.is_empty() {
            // "click here to continue" — close locally, tell the server
            self.dialogue = None;
            return Some(Command::DialogueChoice(0));
        }
        // option rows start 54 px into the box, 16 px apart
        if sy < dy + first_row {
            return None; // the speech text itself
        }
        let idx = ((sy - dy - first_row) / 16) as usize;
        if idx < options.len() {
            Some(Command::DialogueChoice(idx as u8))
        } else {
            None
        }
    }

    /// The trade screen rectangle (centre of the window).
    pub fn trade_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (520, 340);
        // keep the trade screen left of the pack panel so both are clickable
        ((screen_w - w - 270).max(4), 84, w, h)
    }

    /// The incoming-request prompt rectangle.
    pub fn trade_request_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (380, 150);
        ((screen_w - w) / 2, 200, w, h)
    }

    fn trade_buttons(x: i32, y: i32, h: i32) -> ((i32, i32), (i32, i32)) {
        ((x + 300, y + h - 36), (x + 412, y + h - 36))
    }

    fn click_trade_request(&mut self, screen_w: f32, sx: f32, sy: f32) -> Option<Command> {
        let (x, y, w, h) = Self::trade_request_rect(screen_w as i32);
        let (sx, sy) = (sx as i32, sy as i32);
        if !(x..x + w).contains(&sx) || !(y..y + h).contains(&sy) {
            return None;
        }
        let (accept, decline) = (x + 40, x + 220);
        if (accept..accept + 120).contains(&sx) && (y + 95..y + 123).contains(&sy) {
            self.trade_request = None;
            return Some(Command::TradeAction {
                action: trade_action::ACCEPT_REQUEST,
                index: 0,
                amount: 0,
            });
        }
        if (decline..decline + 120).contains(&sx) && (y + 95..y + 123).contains(&sy) {
            self.trade_request = None;
            return Some(Command::TradeAction {
                action: trade_action::DECLINE_REQUEST,
                index: 0,
                amount: 0,
            });
        }
        None
    }

    fn click_trade(&mut self, screen_w: f32, sx: f32, sy: f32) -> Option<Command> {
        let (x, y, w, h) = Self::trade_rect(screen_w as i32);
        let (sx, sy) = (sx as i32, sy as i32);
        if !(x..x + w).contains(&sx) || !(y..y + h).contains(&sy) {
            return None;
        }
        let Some(view) = self.trade.clone() else {
            return None;
        };
        let ((accept_x, button_y), (decline_x, _)) = Self::trade_buttons(x, y, h);
        if (accept_x..accept_x + 100).contains(&sx) && (button_y..button_y + 26).contains(&sy) {
            let action = if view.stage == 1 {
                trade_action::CONFIRM
            } else {
                trade_action::ACCEPT
            };
            return Some(Command::TradeAction {
                action,
                index: 0,
                amount: 0,
            });
        }
        if (decline_x..decline_x + 100).contains(&sx) && (button_y..button_y + 26).contains(&sy) {
            self.trade = None;
            return Some(Command::TradeAction {
                action: trade_action::DECLINE,
                index: 0,
                amount: 0,
            });
        }
        // clicking a row in your own offer returns it to the pack
        let row = ((sy - y - 64) / 20) as usize;
        if sy >= y + 64 && sx < x + 250 && row < view.my_offers.len() {
            return Some(Command::TradeAction {
                action: trade_action::REMOVE,
                index: row as u8,
                amount: 0,
            });
        }
        None
    }

    /// Click routing for the shop panel: rows buy 1 (shift-click 10).
    fn click_shop(&mut self, screen_w: f32, sx: f32, sy: f32) -> Option<Command> {
        let (x, y, w, h) = Self::bank_rect(screen_w as i32); // shop shares the bank slot
        let _ = h;
        let (sx, sy) = (sx as i32, sy as i32);
        if !(x..x + w).contains(&sx) || !(y..y + 300).contains(&sy) {
            return None;
        }
        let Some((npc_index, entries)) = self.shop.clone() else {
            return None;
        };
        if self.cape_offer().is_some() {
            return self.click_cape(screen_w as i32, sx, sy);
        }
        // rows start under the caption, 22 px apart
        let row = ((sy - y - 26) / 22) as usize;
        let Some(entry) = entries.get(row) else {
            return None;
        };
        Some(Command::ShopAction {
            npc_index,
            item: entry.item_id,
            amount: if sx > x + w / 2 { 10 } else { 1 },
            buy: true,
        })
    }

    /// Draws the equipment strip + inventory grid when the panel is open.
    fn draw_item_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        if !self.inv_open {
            return;
        }
        let layout = self.pack_layout(screen.width as i32, screen.height as i32);
        let (px, py, pw, ph) = (layout.x, layout.y, layout.width, layout.height());
        crate::app::draw_stone_panel(screen, [px, py, pw, ph]);
        font.draw(
            screen,
            layout.cells_x(),
            py + 4,
            13,
            GOLD,
            true,
            "Equipment",
        );
        let cell_w = layout.cell_width(PackLayout::EQUIP_COLS);
        let cell_h = layout.cell_h;
        let strip_y = layout.equipment_y();
        for col in 0..PackLayout::EQUIP_COLS {
            let cx = layout.cells_x() + col * cell_w;
            screen.rect_outline(cx, strip_y, cell_w, cell_h, GRAY);
            if let Some(item) = self.equipment.iter().find(|i| i.slot as i32 == col) {
                self.item_icons.draw(
                    screen,
                    font,
                    item.item_id,
                    item.amount,
                    &item.name,
                    [cx + 2, strip_y + 2, cell_w - 4, cell_h - 4],
                    false,
                );
            }
        }
        let cell_w = layout.cell_width(PackLayout::INV_COLS);
        let grid_y = layout.inventory_y();
        font.draw(
            screen,
            layout.cells_x(),
            grid_y - PackLayout::HEADER + 4,
            13,
            GOLD,
            true,
            self.magic.target.unwrap_or("Inventory"),
        );
        for row in 0..PackLayout::INV_ROWS {
            for col in 0..PackLayout::INV_COLS {
                let slot = (row * PackLayout::INV_COLS + col) as u8;
                let cx = layout.cells_x() + col * cell_w;
                let cy = grid_y + row * cell_h;
                screen.rect_outline(cx, cy, cell_w, cell_h, DARK);
                if let Some(item) = self.inventory.iter().find(|i| i.slot == slot) {
                    self.item_icons.draw(
                        screen,
                        font,
                        item.item_id,
                        item.amount,
                        &item.name,
                        [cx + 2, cy + 2, cell_w - 4, cell_h - 4],
                        true,
                    );
                }
            }
        }
    }

    // ---- #90: skills, equipment stats, price checker and notes ------------

    /// The skills tab panel (centre of the screen).
    pub fn skills_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (390, 330);
        ((screen_w - w) / 2, 84, w, h)
    }

    /// The equipment-stats panel.
    pub fn equipment_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (360, 330);
        ((screen_w - w) / 2, 84, w, h)
    }

    /// The price-checker panel.
    pub fn price_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (360, 330);
        ((screen_w - w) / 2, 84, w, h)
    }

    /// The notes panel.
    pub fn notes_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (420, 300);
        ((screen_w - w) / 2, 100, w, h)
    }

    pub fn skill(&self, id: usize) -> SkillState {
        self.skills.get(id).copied().unwrap_or_default()
    }

    /// Temporary cape boosts above 99 don't count towards the stats-tab total.
    pub fn total_level(&self) -> u32 {
        self.skills.iter().map(|s| s.level.min(99) as u32).sum()
    }

    pub fn total_xp(&self) -> u64 {
        self.skills.iter().map(|s| s.xp.max(0) as u64).sum()
    }

    /// The worn equipment's summed attack/defence bonuses.
    pub fn worn_bonuses(&self) -> WornBonuses {
        WornBonuses::sum(self.equipment.iter().map(|i| i.item_id))
    }

    fn draw_skill_icon(&mut self, screen: &mut Screen, font: &mut Font, icon: u16, x: i32, y: i32) {
        let pack = self.sprites.pack(icon);
        if let Some(pack) = pack {
            crate::sprites::SpriteCache::draw(screen, &pack, 0, x, y);
        } else {
            screen.fill_rect(x, y, 16, 16, DARK);
            screen.rect_outline(x, y, 16, 16, GRAY);
            font.draw(screen, x + 4, y + 3, 10, GOLD, false, "?");
        }
    }

    fn draw_skills_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::skills_rect(screen.width as i32);
        screen.blend_rect(x, y, w, h, BLACK, 235);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(screen, x + 10, y + 6, 15, GOLD, true, "Skills");
        let cell_w = 126;
        let cell_h = 34;
        let grid_y = y + 28;
        for (row, skill) in SKILLS.iter().enumerate() {
            let col = row % 3;
            let line = row / 3;
            let cx = x + 8 + col as i32 * cell_w;
            let cy = grid_y + line as i32 * cell_h;
            let state = self.skills[skill.id];
            self.draw_skill_icon(screen, font, skill.icon, cx, cy + 4);
            font.draw(screen, cx + 22, cy + 2, 11, WHITE, false, skill.name);
            let level_color = if state.level >= 99 { GOLD } else { CYAN };
            font.draw(
                screen,
                cx + 22,
                cy + 16,
                11,
                level_color,
                false,
                &format!("Level {}", state.level),
            );
        }
        let footer = format!(
            "Total level: {}   Total XP: {}",
            self.total_level(),
            self.total_xp()
        );
        font.draw(screen, x + 10, y + h - 20, 12, GOLD, false, &footer);
        // hover tooltip: exact XP and XP to the next level
        let (mx, my) = (self.mouse.0 as i32, self.mouse.1 as i32);
        if (x..x + w).contains(&mx) && (grid_y..grid_y + 8 * cell_h).contains(&my) {
            let col = (mx - x - 8) / cell_w;
            let line = (my - grid_y) / cell_h;
            if (0..3).contains(&col) && (0..8).contains(&line) {
                let idx = (line * 3 + col) as usize;
                if let Some(skill) = SKILLS.get(idx) {
                    let state = self.skills[skill.id];
                    let needed = crate::skills::xp_to_next(state.level, state.xp);
                    let (tx, ty) = ((mx + 12).min(x + w - 190), (my + 12).min(y + h - 78));
                    screen.blend_rect(tx, ty, 180, 66, BLACK, 245);
                    screen.rect_outline(tx, ty, 180, 66, GOLD);
                    font.draw(screen, tx + 6, ty + 5, 12, GOLD, false, skill.name);
                    font.draw(
                        screen,
                        tx + 6,
                        ty + 21,
                        11,
                        WHITE,
                        false,
                        &format!("Level {}", state.level),
                    );
                    font.draw(
                        screen,
                        tx + 6,
                        ty + 36,
                        11,
                        WHITE,
                        false,
                        &format!("XP: {}", state.xp.max(0)),
                    );
                    let next = if state.level >= 99 {
                        "Next level: maximum".to_string()
                    } else {
                        format!("Next level: {needed} XP")
                    };
                    font.draw(screen, tx + 6, ty + 51, 11, GRAY, false, &next);
                }
            }
        }
    }

    fn draw_equipment_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::equipment_rect(screen.width as i32);
        screen.blend_rect(x, y, w, h, BLACK, 235);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(screen, x + 10, y + 6, 15, GOLD, true, "Equipment Stats");
        let worn = self.worn_bonuses();
        font.draw(
            screen,
            x + 10,
            y + 26,
            11,
            GRAY,
            false,
            &format!("{} item(s) worn", self.equipment.len()),
        );
        let labels = ["Stab", "Slash", "Crush", "Magic", "Range"];
        let mut row = 0;
        font.draw(screen, x + 10, y + 44, 12, GOLD, false, "Attack");
        for (i, label) in labels.iter().enumerate() {
            let text = format!("{label}: {}", worn.attack[i]);
            font.draw(screen, x + 20, y + 60 + row * 15, 11, WHITE, false, &text);
            row += 1;
        }
        row = 0;
        font.draw(screen, x + 190, y + 44, 12, GOLD, false, "Defence");
        for (i, label) in labels.iter().enumerate() {
            let text = format!("{label}: {}", worn.defence[i]);
            font.draw(screen, x + 200, y + 60 + row * 15, 11, WHITE, false, &text);
            row += 1;
        }
        font.draw(
            screen,
            x + 10,
            y + 148,
            11,
            WHITE,
            false,
            &format!("Strength: {}", worn.strength),
        );
        font.draw(
            screen,
            x + 190,
            y + 148,
            11,
            WHITE,
            false,
            &format!("Prayer: {}", worn.prayer),
        );
        font.draw(
            screen,
            x + 10,
            y + 164,
            11,
            WHITE,
            false,
            &format!("Ranged strength: {}", worn.ranged_strength),
        );
        let mut ry = y + 188;
        font.draw(screen, x + 10, ry, 12, GOLD, false, "Worn");
        ry += 16;
        for item in self.equipment.iter().take(6) {
            font.draw(
                screen,
                x + 20,
                ry,
                11,
                WHITE,
                false,
                &format!("Slot {}: {}", item.slot, first_word(&item.name)),
            );
            ry += 14;
        }
        font.draw(
            screen,
            x + 10,
            y + h - 18,
            10,
            GRAY,
            false,
            "Equip items in the Inventory tab to change these numbers",
        );
    }

    fn draw_price_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::price_rect(screen.width as i32);
        screen.blend_rect(x, y, w, h, BLACK, 235);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(screen, x + 10, y + 6, 15, GOLD, true, "Price Checker");
        let table = crate::itemdata::ItemStats::global();
        let mut total = 0i64;
        let mut ry = y + 28;
        for item in self.inventory.iter().take(14) {
            let unit = table.price(item.item_id);
            total += unit as i64 * item.amount as i64;
            font.draw(
                screen,
                x + 10,
                ry,
                11,
                WHITE,
                false,
                &format!(
                    "{} x{} — {} gp each",
                    first_word(&item.name),
                    item.amount,
                    unit
                ),
            );
            ry += 16;
        }
        if self.inventory.is_empty() {
            font.draw(screen, x + 10, ry, 11, GRAY, false, "The pack is empty.");
        }
        font.draw(
            screen,
            x + 10,
            y + h - 20,
            12,
            GOLD,
            false,
            &format!("Total: {total} gp"),
        );
    }

    fn draw_notes_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::notes_rect(screen.width as i32);
        screen.blend_rect(x, y, w, h, BLACK, 235);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(screen, x + 10, y + 6, 15, GOLD, true, "Notes");
        font.draw(screen, x + w - 92, y + 6, 11, GRAY, false, "N: close");
        let mut ry = y + 28;
        if self.notes.is_empty() {
            font.draw(
                screen,
                x + 10,
                ry,
                11,
                GRAY,
                false,
                "Type to add a note. Enter starts a new line.",
            );
        }
        for line in self.notes.lines() {
            font.draw(screen, x + 10, ry, 11, WHITE, false, line);
            ry += 14;
            if ry > y + h - 18 {
                break;
            }
        }
    }

    fn draw_level_up(&mut self, screen: &mut Screen, font: &mut Font) {
        let Some((skill, level)) = self.level_up else {
            return;
        };
        let name = SKILLS
            .iter()
            .find(|r| r.id == skill as usize)
            .map(|r| r.name)
            .unwrap_or("Skill");
        let (w, h) = (420, 92);
        let x = (screen.width as i32 - w) / 2;
        let y = 110;
        screen.blend_rect(x, y, w, h, BLACK, 240);
        screen.rect_outline(x, y, w, h, GOLD);
        font.draw(
            screen,
            x + 14,
            y + 12,
            16,
            GOLD,
            true,
            "Congratulations, you just advanced a level!",
        );
        font.draw(
            screen,
            x + 14,
            y + 40,
            14,
            WHITE,
            false,
            &format!("Your {name} level is now {level}."),
        );
        font.draw(
            screen,
            x + 14,
            y + 66,
            11,
            GRAY,
            false,
            "Click the Skills tab to see your new level.",
        );
    }

    // ---- rendering --------------------------------------------------------

    /// Terrain mesh around the player, anchored to the 16-tile region block
    /// (see [`GameState::current_anchor`]).
    pub fn terrain_mesh(&mut self) -> mesh::MeshBuilder {
        let ax = (self.player.x as i32 / 16) * 16;
        let ay = (self.player.y as i32 / 16) * 16;
        mesh::build_terrain(&mut self.map, self.player.plane, ax, ay, 64)
    }

    /// The current terrain anchor (rebuild trigger for the caller).
    pub fn current_anchor(&self) -> (i32, i32, u8) {
        (
            (self.player.x as i32 / 16) * 16,
            (self.player.y as i32 / 16) * 16,
            self.player.plane,
        )
    }

    /// Static world-object mesh (walls, scenery) from the region's `l`
    /// files — real cache models placed per loc entry. Rebuilt on the same
    /// anchor as the terrain; locs outside a 40-tile radius are skipped to
    /// bound the vertex count (they are far beyond the camera anyway).
    pub fn objects_mesh(&mut self) -> mesh::MeshBuilder {
        let plane = self.player.plane;
        let ax = (self.player.x as i32 / 16) * 16;
        let ay = (self.player.y as i32 / 16) * 16;
        let radius = 40;
        let mut b = mesh::MeshBuilder::new();
        let chunk_span = radius / 64 + 1;
        let base_cx = (ax / 64 - chunk_span).max(0);
        let base_cy = (ay / 64 - chunk_span).max(0);
        let end_cx = (ax + radius) / 64 + chunk_span;
        let end_cy = (ay + radius) / 64 + chunk_span;
        for cry in base_cy..=end_cy {
            for crx in base_cx..=end_cx {
                let Some(locs) = self.map.locs_chunk(crx, cry) else {
                    continue;
                };
                let walls: HashMap<_, _> = locs
                    .iter()
                    .filter(|loc| loc.plane == plane && loc.loc_type <= 3)
                    .map(|loc| ((loc.x, loc.y), loc.obj_id))
                    .collect();
                for loc in locs.iter() {
                    let roof = matches!(loc.loc_type, 12..=21) && loc.plane == plane + 1;
                    if !(loc.plane == plane && matches!(loc.loc_type, 0..=11 | 22)
                        || roof && !self.options.hide_roofs)
                    {
                        continue;
                    }
                    let wx = crx * 64 + loc.x as i32;
                    let wy = cry * 64 + loc.y as i32;
                    // server-side interactive objects own their tile (doors,
                    // seeded trees/rocks): the static loc is skipped so the
                    // interactive state (open door / stump) renders alone
                    if self.objects.iter().any(|o| {
                        o.x as i32 == wx
                            && o.y as i32 == wy
                            && o.plane == loc.plane
                            && o.obj_id == loc.obj_id
                    }) {
                        continue;
                    }
                    if (wx - ax).abs() > radius || (wy - ay).abs() > radius {
                        continue;
                    }
                    let Some(def) = self.models.loc_def(loc.obj_id) else {
                        continue;
                    };
                    let (x, y) = (wx as u16, wy as u16);
                    let size = loc_size(def.size_x, def.size_y, loc.loc_type, loc.rotation);
                    let [mut center_x, mut ground, mut center_y] =
                        loc_origin(&mut self.map, x, y, plane, size);
                    if roof {
                        ground += 1.875;
                    }
                    let angle = loc.rotation;
                    let other_side = (angle + 2) & 3;
                    let (shape, angles) = match loc.loc_type {
                        2 => (2, [Some(angle + 4), Some((angle + 1) & 3)]),
                        5 | 6 | 8 => {
                            let wall_size = walls
                                .get(&(loc.x, loc.y))
                                .and_then(|&id| self.models.loc_def(id))
                                .map_or(16, |wall| wall.wall_offset);
                            let [dx, dy] = if loc.loc_type == 5 {
                                [[1, 0], [0, -1], [-1, 0], [0, 1]][usize::from(angle)]
                            } else {
                                [[1, -1], [-1, -1], [-1, 1], [1, 1]][usize::from(angle)]
                            };
                            let distance = f32::from(if loc.loc_type == 5 {
                                wall_size
                            } else {
                                wall_size / 2
                            }) / 128.0;
                            center_x += dx as f32 * distance;
                            center_y += dy as f32 * distance;
                            match loc.loc_type {
                                5 => (4, [Some(angle), None]),
                                6 => (4, [Some(angle + 4), None]),
                                _ => (4, [Some(angle + 4), Some(other_side + 4)]),
                            }
                        }
                        7 => (4, [Some(other_side + 4), None]),
                        11 => (10, [Some(angle + 4), None]),
                        shape => (shape, [Some(angle), None]),
                    };
                    for angle in angles.into_iter().flatten() {
                        if let Some(model) = self.models.loc_model(loc.obj_id, shape, angle) {
                            push_model(
                                &mut b,
                                &model.verts,
                                &model,
                                center_x,
                                center_y,
                                ground,
                                0,
                                1.0,
                                [0.0; 3],
                                0.0,
                            );
                        }
                    }
                }
            }
        }
        b
    }

    /// The current objects anchor (rebuild trigger for the caller).
    pub fn current_objects_anchor(&self) -> (i32, i32, u8) {
        self.current_anchor()
    }

    /// Per-frame entity mesh: real cache models for the interactive
    /// objects, NPCs and the local player (with cache animations), plus
    /// ground diamonds for ground items and click targets.
    pub fn marker_mesh(&mut self) -> mesh::MeshBuilder {
        let mut builder = mesh::MeshBuilder::new();
        self.build_markers(&mut builder);
        builder
    }

    /// Advance NPCs in both map and model views, including removed corpses.
    fn advance_npcs(&mut self, delta: f32) -> Vec<(NpcView, Option<(u16, u16)>)> {
        // Corpse clocks expire even while culled or on another plane.
        let expired: Vec<_> = self
            .npc_corpses
            .iter_mut()
            .filter_map(|(index, corpse)| {
                corpse.remaining_ms -= delta.max(0.);
                (corpse.remaining_ms <= 0.
                    || self
                        .npc_anims
                        .get(index)
                        .is_none_or(|anim| anim.action.id().is_none()))
                .then_some(*index)
            })
            .collect();
        for index in expired {
            self.npc_corpses.remove(&index);
            self.npc_anims.remove(&index);
        }
        let npc_views: Vec<_> = self
            .npcs
            .values()
            .map(|npc| {
                self.npc_corpses
                    .get(&npc.index)
                    .map_or(*npc, |corpse| corpse.view)
            })
            .chain(
                self.npc_corpses
                    .values()
                    .filter(|corpse| !self.npcs.contains_key(&corpse.life.index))
                    .map(|corpse| corpse.view),
            )
            .collect();
        let mut frames = Vec::with_capacity(npc_views.len());
        let mut finished = Vec::new();
        for npc in npc_views {
            let anim = self
                .npc_anims
                .entry(npc.index)
                .or_insert_with(|| EntityAnim::for_npc(npc.npc_id, &mut self.models));
            let moved = anim.observe_position(npc.x, npc.y, npc.plane, delta);
            let keyframe = anim.update(moved, delta, &mut self.models);
            if self.npc_corpses.contains_key(&npc.index) && anim.action.id().is_none() {
                finished.push(npc.index);
            } else {
                frames.push((npc, keyframe));
            }
        }
        for index in finished {
            self.npc_corpses.remove(&index);
            self.npc_anims.remove(&index);
        }
        frames
    }

    /// Reuse the dynamic mesh's allocation between frames.
    pub fn build_markers(&mut self, b: &mut mesh::MeshBuilder) {
        let plane = self.player.plane;
        let delta = self.frame_delta_ms;
        b.idx.clear();
        b.verts.clear();
        let (px, py) = (self.player.x, self.player.y);
        let nearby = |x: u16, y: u16| x.abs_diff(px) <= 32 && y.abs_diff(py) <= 32;

        // ground items stay as diamonds
        for item in &self.ground_items {
            if item.plane == plane && nearby(item.x, item.y) {
                let y = self.map.corner_height(item.x, item.y, plane);
                b.ground_marker(item.x, item.y, y, [0.4, 1.0, 1.0], 0.55);
            }
        }

        // interactive objects: real models (stumps when depleted, doors
        // rotated open — the server's depleted flag doubles as "open")
        for obj in &self.objects {
            if obj.plane != plane || !nearby(obj.x, obj.y) {
                continue;
            }
            if skilling_games::draw(b, &mut self.map, obj)
                || competition::draw(b, &mut self.map, obj)
                || construction::draw(b, &mut self.map, obj)
                || arenas::draw(b, &mut self.map, obj)
                || activities::draw(b, &mut self.map, obj)
            {
                continue;
            }
            let is_door = is_door(obj.obj_id);
            let (draw_id, depleted) = if obj.depleted != 0 {
                (depleted_object_id(obj.obj_id).unwrap_or(obj.obj_id), true)
            } else {
                (obj.obj_id, false)
            };
            // Use the map orientation for an interactive door so replacing
            // its static copy does not move it to a different wall.
            let map_angle = if is_door {
                self.map
                    .locs_chunk(i32::from(obj.x / 64), i32::from(obj.y / 64))
                    .and_then(|locs| {
                        locs.iter()
                            .find(|loc| {
                                loc.obj_id == obj.obj_id
                                    && loc.plane == obj.plane
                                    && u16::from(loc.x) == obj.x % 64
                                    && u16::from(loc.y) == obj.y % 64
                            })
                            .map(|loc| loc.rotation)
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            let model_type = if is_door { 0 } else { 10 };
            let angle = (map_angle + u8::from(is_door && depleted)) & 3;
            let Some(model) = self.models.loc_model(draw_id, model_type, angle) else {
                let y = self.map.corner_height(obj.x, obj.y, plane);
                b.ground_marker(obj.x, obj.y, y, [0.2, 0.2, 0.2], 0.85);
                continue;
            };
            let size = self.models.loc_def(draw_id).map_or([1, 1], |def| {
                loc_size(def.size_x, def.size_y, model_type, angle)
            });
            let [center_x, ground, center_y] = loc_origin(&mut self.map, obj.x, obj.y, plane, size);
            // depleted rocks/fishing spots render darker and smaller
            let (tint, amount, scale) = if depleted && !is_door {
                ([0.25, 0.25, 0.25], 0.55, 0.9)
            } else {
                ([0.0; 3], 0.0, 1.0)
            };
            push_model(
                b,
                &model.verts,
                &model,
                center_x,
                center_y,
                ground,
                0,
                scale,
                tint,
                amount,
            );
        }

        // NPC action and movement poses have separate playback clocks.
        for (npc, keyframe) in self.advance_npcs(delta) {
            let anim = self.npc_anims.get_mut(&npc.index).unwrap();
            if npc.plane != plane || !nearby(npc.x, npc.y) {
                continue;
            }
            if !self.npc_corpses.contains_key(&npc.index)
                && activities::actor(b, &mut self.map, &npc)
            {
                continue;
            }
            let (nx, ny) = anim.render_position();
            let ground = self.map.surface_height(nx + 0.5, ny + 0.5, plane);
            if let Some(composite) = self.models.npc_mesh(npc.npc_id) {
                let verts = keyframe.and_then(|(skel_id, frame_idx)| {
                    let skel = self.models.skeleton(skel_id)?;
                    Some(crate::models::animate_mesh(&composite, &skel, frame_idx))
                });
                let verts: &[[f32; 3]] = verts.as_deref().unwrap_or(&composite.mesh.verts);
                push_model_yaw(
                    b,
                    verts,
                    &composite.mesh,
                    nx + 0.5,
                    ny + 0.5,
                    ground,
                    anim.heading.yaw(),
                    1.0,
                    [0.0; 3],
                    0.0,
                );
                // red diamond under attackable NPCs (click target aid)
                if !self.npc_corpses.contains_key(&npc.index) {
                    b.actor_marker(nx, ny, ground, [0.85, 0.1, 0.1], 0.5);
                }
            } else {
                b.actor_marker(nx, ny, ground, [0.85, 0.1, 0.1], 0.7);
            }
        }

        for other in self.others.values_mut() {
            let view = &other.view;
            if view.plane == plane {
                Self::place_player(
                    b,
                    &mut self.models,
                    &mut self.map,
                    &mut other.anim,
                    (view.x, view.y, plane),
                    Some(view.design),
                    delta,
                    [0.8, 0.9, 1.0],
                );
            }
        }
        let design = if self.tutorial_step == Some(0) {
            Some(self.setup.design)
        } else {
            self.design
        };
        self.cam3.target = Self::place_player(
            b,
            &mut self.models,
            &mut self.map,
            &mut self.player_anim,
            (px, py, plane),
            design,
            delta,
            [1.0, 0.84, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn place_player(
        b: &mut mesh::MeshBuilder,
        models: &mut ModelCache,
        map: &mut WorldMap,
        anim: &mut EntityAnim,
        (px, py, plane): (u16, u16, u8),
        design: Option<CharacterDesign>,
        delta: f32,
        marker: [f32; 3],
    ) -> [f32; 3] {
        let moved = anim.observe_position(px, py, plane, delta);
        let keyframe = anim.update(moved, delta, models);
        let (rx, ry) = anim.render_position();
        let ground = map.surface_height(rx + 0.5, ry + 0.5, plane);
        if let Some(composite) = models.player_mesh(design) {
            let verts = keyframe.and_then(|(skel_id, frame_idx)| {
                let skel = models.skeleton(skel_id)?;
                Some(crate::models::animate_mesh(&composite, &skel, frame_idx))
            });
            let verts = verts.as_deref().unwrap_or(&composite.mesh.verts);
            push_model_yaw(
                b,
                verts,
                &composite.mesh,
                rx + 0.5,
                ry + 0.5,
                ground,
                anim.heading.yaw(),
                1.0,
                [0.0; 3],
                0.0,
            );
            b.actor_marker(rx, ry, ground, marker, 0.55);
        } else {
            b.actor_marker(rx, ry, ground, marker, 0.8);
        }
        [rx + 0.5, ground, ry + 0.5]
    }

    fn draw_player_labels(&mut self, screen: &mut Screen, font: &mut Font) {
        let (w, h) = (screen.width as f32, screen.height as f32);
        let mut lines = Vec::new();
        let mut labels = Vec::new();
        for (who, actor) in self
            .others
            .iter()
            .map(|(name, p)| (name.as_str(), Some(p)))
            .chain(std::iter::once(("", None)))
        {
            let (name, anim, x, y, color) = match actor {
                Some(p) if p.view.plane != self.player.plane => continue,
                Some(p) => (who, &p.anim, p.view.x, p.view.y, WHITE),
                None => (
                    self.username.as_str(),
                    &self.player_anim,
                    self.player.x,
                    self.player.y,
                    GOLD,
                ),
            };
            let (sx, sy) = if self.mode3d {
                let (x, y) = anim.render_position();
                let ground = self.map.surface_height(x + 0.5, y + 0.5, self.player.plane);
                let Some((sx, sy)) =
                    self.cam3
                        .world_to_screen(w, h, [x + 0.5, ground + 1.65, y + 0.5])
                else {
                    continue;
                };
                (sx as i32, sy as i32 - 16)
            } else {
                let (sx, sy) = self.camera.world_to_screen(w, h, x, y);
                let rad = (self.camera.zoom * 0.32).max(4.0) as i32;
                screen.fill_rect(sx as i32 - rad, sy as i32 - rad, rad * 2, rad * 2, color);
                screen.rect_outline(
                    sx as i32 - rad - 1,
                    sy as i32 - rad - 1,
                    rad * 2 + 2,
                    rad * 2 + 2,
                    WHITE,
                );
                (sx as i32, sy as i32 - rad - 20)
            };
            if actor.is_none() {
                if let Some(emote) = &self.cape_emote {
                    let top = if self.speech.contains_key(who) {
                        sy - 18
                    } else {
                        sy
                    };
                    emote.draw(screen, sx, top);
                }
            }
            let tw = font.width(11, name);
            labels.push((sx - tw / 2, sy, color, name));
            if let Some((text, _)) = self.speech.get(who) {
                lines.push((sx, sy - 18, text.as_str()));
            }
        }
        for (x, y, color, name) in labels {
            font.draw(screen, x, y, 11, color, true, name);
        }
        let mut occupied: Vec<(i32, i32, i32)> = Vec::new();
        for (sx, mut y, text) in lines {
            let text = font.fit_prefix(14, true, text, (w as i32 - 8).max(0));
            let width = font.width(14, text);
            let x = (sx - width / 2).clamp(2, (w as i32 - width - 2).max(2));
            for &(left, right, top) in &occupied {
                if x < right && x + width > left && (y - top).abs() < 18 {
                    y = top - 18;
                }
            }
            occupied.push((x, x + width, y));
            font.draw(screen, x + 1, y + 1, 14, BLACK, true, text);
            font.draw(screen, x, y, 14, pack(255, 255, 0), true, text);
        }
    }

    /// Draws the full playing screen.
    pub fn draw(&mut self, screen: &mut Screen, font: &mut Font) {
        if !self.mode3d {
            self.advance_npcs(self.frame_delta_ms);
        }
        if let Some(emote) = &mut self.cape_emote {
            if emote.finished(self.frame_delta_ms) {
                self.cape_emote = None;
            }
        }
        self.speech.retain(|_, (_, remaining)| {
            *remaining -= self.frame_delta_ms.max(0.0);
            *remaining > 0.0
        });
        if self.level_up_ms > 0.0 {
            self.level_up_ms -= self.frame_delta_ms.max(0.0);
            if self.level_up_ms <= 0.0 {
                self.level_up = None;
            }
        }
        if let Some(atlas) = &mut self.atlas {
            atlas.draw(screen, font, &self.map, &self.player, self.mouse);
            return;
        }
        if self.mode3d {
            self.draw_3d(screen, font);
            return;
        }
        let (w, h) = (screen.width as f32, screen.height as f32);
        // terrain tiles
        let zoom = self.camera.zoom;
        let tiles_x = (w / zoom).ceil() as i32 + 2;
        let tiles_y = (h / zoom).ceil() as i32 + 2;
        let (center_tx, center_ty) = (
            self.camera.center_x.floor() as i32,
            self.camera.center_y.floor() as i32,
        );
        for dy in -tiles_y / 2 - 1..=tiles_y / 2 + 1 {
            for dx in -tiles_x / 2 - 1..=tiles_x / 2 + 1 {
                let tx = center_tx + dx;
                let ty = center_ty + dy;
                if !(0..=30000).contains(&tx) || !(0..=30000).contains(&ty) {
                    continue;
                }
                let (sx, sy) = self.camera.world_to_screen(
                    w,
                    h,
                    tx.clamp(0, u16::MAX as i32) as u16,
                    ty.clamp(0, u16::MAX as i32) as u16,
                );
                let (r, g, b) = self.map.tile_color(tx as u16, ty as u16, self.player.plane);
                let (x0, y0) = (sx - zoom / 2.0, sy - zoom / 2.0);
                screen.fill_rect(
                    x0.floor() as i32,
                    y0.floor() as i32,
                    zoom.ceil() as i32 + 1,
                    zoom.ceil() as i32 + 1,
                    pack(r, g, b),
                );
                if zoom >= 18.0 {
                    screen.px(
                        x0.floor() as i32,
                        y0.floor() as i32,
                        blend_rect_alpha(0.25, r, g, b),
                    );
                }
            }
        }

        construction::draw_rooms(screen, &self.camera, &self.objects);

        // click marker
        if let Some((mx, my)) = self.click_marker {
            let (sx, sy) = self.camera.world_to_screen(w, h, mx, my);
            screen.line(
                (sx - 6.0) as i32,
                (sy - 6.0) as i32,
                (sx + 6.0) as i32,
                (sy + 6.0) as i32,
                GOLD,
            );
            screen.line(
                (sx - 6.0) as i32,
                (sy + 6.0) as i32,
                (sx + 6.0) as i32,
                (sy - 6.0) as i32,
                GOLD,
            );
        }

        // NPCs: red dot + hp bar + label
        for npc in self.npcs.values() {
            if npc.plane != self.player.plane {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, npc.x, npc.y);
            let rad = (zoom * 0.3).max(3.0) as i32;
            screen.fill_rect(sx as i32 - rad, sy as i32 - rad, rad * 2, rad * 2, RED);
            screen.rect_outline(sx as i32 - rad, sy as i32 - rad, rad * 2, rad * 2, BLACK);
            for (slot, (damage, kind)) in self.visible_npc_hits(npc.index).enumerate() {
                let color = match kind {
                    0 => 0x4080ff,
                    2 => GREEN,
                    _ => RED,
                };
                font.draw(
                    screen,
                    sx as i32 - 8,
                    sy as i32 + 8 + slot as i32 * 14,
                    12,
                    color,
                    false,
                    &damage.to_string(),
                );
            }
            if npc.hp_pct < 100 {
                let bar_w = rad * 2;
                screen.fill_rect(sx as i32 - rad, sy as i32 - rad - 6, bar_w, 4, DARK);
                screen.fill_rect(
                    sx as i32 - rad,
                    sy as i32 - rad - 6,
                    ((bar_w as f32 * npc.hp_pct as f32 / 100.0) as i32).max(0),
                    4,
                    GREEN,
                );
            }
            if zoom >= 14.0 {
                let label = npc_name(npc.npc_id);
                let tw = font.width(11, label);
                font.draw(
                    screen,
                    sx as i32 - tw / 2,
                    sy as i32 - rad - 22,
                    11,
                    WHITE,
                    false,
                    label,
                );
            }
        }

        // ground items: small cyan diamond + label
        for item in &self.ground_items {
            if item.plane != self.player.plane {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, item.x, item.y);
            let rad = (zoom * 0.22).max(2.5) as i32;
            let (cx, cy) = (sx as i32, sy as i32);
            // diamond outline
            for (dx, dy) in [(-rad, 0), (rad, 0), (0, -rad), (0, rad)] {
                screen.px(cx + dx, cy + dy, CYAN);
                screen.px(cx + dx / 2, cy + dy / 2, CYAN);
            }
            if zoom >= 14.0 {
                let label = item_name(item.item_id);
                let tw = font.width(10, label);
                font.draw(screen, cx - tw / 2, cy + rad + 3, 10, CYAN, false, label);
            }
        }

        // interactive objects: green squares (dimmed when depleted)
        for obj in &self.objects {
            if obj.plane != self.player.plane || construction::floor(obj.obj_id) {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, obj.x, obj.y);
            let size = ((zoom * 0.8).ceil() as i32).max(4);
            let (x0, y0) = (sx as i32 - size / 2, sy as i32 - size / 2);
            let color = if obj.depleted != 0 {
                0x35_35_35 // stump / empty rock: dark grey
            } else {
                0x1F_7A_1F // healthy tree / rock / spot: deep green
            };
            screen.fill_rect(x0, y0, size, size, color);
            screen.rect_outline(x0, y0, size, size, BLACK);
            if zoom >= 14.0 {
                let label = object_name(obj.obj_id);
                let tw = font.width(10, label);
                let ty = if obj.depleted != 0 {
                    y0 + size + 2
                } else {
                    y0 - 14
                };
                font.draw(
                    screen,
                    x0 + size / 2 - tw / 2,
                    ty,
                    10,
                    if obj.depleted != 0 { GRAY } else { GREEN },
                    false,
                    label,
                );
            }
        }

        self.draw_player_labels(screen, font);
        self.draw_darkness(screen);
        screen.light_scene(self.options.light());
        self.draw_interface(screen, font);
    }

    /// 3D mode: the wgpu backend draws the world (terrain mesh + markers);
    /// the software screen only carries the alpha-composited HUD layer:
    /// projected labels/bars for entities plus the usual chat/panels.
    fn draw_3d(&mut self, screen: &mut Screen, font: &mut Font) {
        let (w, h) = (screen.width as f32, screen.height as f32);
        screen.clear_transparent();
        let plane = self.player.plane;

        // click marker cross at the walked tile
        if let Some((mx, my)) = self.click_marker {
            let y = self.map.corner_height(mx, my, plane) + 0.1;
            if let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [mx as f32 + 0.5, y, my as f32 + 0.5])
            {
                let (sx, sy) = (sx as i32, sy as i32);
                screen.line(sx - 6, sy - 6, sx + 6, sy + 6, GOLD);
                screen.line(sx - 6, sy + 6, sx + 6, sy - 6, GOLD);
            }
        }

        // NPCs: hp bar + label over the marker
        for npc in self.npcs.values() {
            if npc.plane != plane {
                continue;
            }
            let (nx, ny) = self
                .npc_anims
                .get(&npc.index)
                .map(EntityAnim::render_position)
                .unwrap_or((f32::from(npc.x), f32::from(npc.y)));
            let y = self.map.surface_height(nx + 0.5, ny + 0.5, plane) + 1.0;
            let Some((sx, sy)) = self.cam3.world_to_screen(w, h, [nx + 0.5, y, ny + 0.5]) else {
                continue;
            };
            let (sx, sy) = (sx as i32, sy as i32);
            for (slot, (damage, kind)) in self.visible_npc_hits(npc.index).enumerate() {
                let color = match kind {
                    0 => 0x4080ff,
                    2 => GREEN,
                    _ => RED,
                };
                font.draw(
                    screen,
                    sx as i32 - 8,
                    sy as i32 + 8 + slot as i32 * 14,
                    12,
                    color,
                    false,
                    &damage.to_string(),
                );
            }
            if npc.hp_pct < 100 {
                screen.fill_rect(sx - 12, sy - 4, 24, 4, DARK);
                screen.fill_rect(
                    sx - 12,
                    sy - 4,
                    ((24.0 * npc.hp_pct as f32 / 100.0) as i32).max(0),
                    4,
                    GREEN,
                );
            }
            let label = npc_name(npc.npc_id);
            let tw = font.width(11, label);
            font.draw(screen, sx - tw / 2, sy - 22, 11, WHITE, false, label);
        }

        // ground items: label under the marker
        for item in &self.ground_items {
            if item.plane != plane {
                continue;
            }
            let y = self.map.corner_height(item.x, item.y, plane);
            let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [item.x as f32 + 0.5, y, item.y as f32 + 0.5])
            else {
                continue;
            };
            let label = item_name(item.item_id);
            let tw = font.width(10, label);
            font.draw(
                screen,
                sx as i32 - tw / 2,
                sy as i32 + 4,
                10,
                CYAN,
                false,
                label,
            );
        }

        // interactive objects: label above
        for obj in &self.objects {
            if obj.plane != plane || construction::floor(obj.obj_id) {
                continue;
            }
            let y = self.map.corner_height(obj.x, obj.y, plane) + 1.0;
            let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [obj.x as f32 + 0.5, y, obj.y as f32 + 0.5])
            else {
                continue;
            };
            let label = object_name(obj.obj_id);
            let tw = font.width(10, label);
            font.draw(
                screen,
                sx as i32 - tw / 2,
                sy as i32 - 16,
                10,
                if obj.depleted != 0 { GRAY } else { GREEN },
                false,
                label,
            );
        }

        self.draw_player_labels(screen, font);
        self.draw_darkness(screen);
        self.draw_interface(screen, font);
    }

    /// Draws the darkness overlay (#110) over the world view, under the HUD.
    fn draw_darkness(&self, screen: &mut Screen) {
        let alpha = match self.overlay {
            96 => 235,
            97 => 150,
            98 => 90,
            _ => return,
        };
        screen.blend_rect(
            0,
            0,
            screen.width as i32,
            screen.height as i32,
            BLACK,
            alpha,
        );
    }

    fn draw_interface(&mut self, screen: &mut Screen, font: &mut Font) {
        self.draw_hud(screen, font);
        self.draw_item_panel(screen, font);
        self.draw_overlays(screen, font);
        self.draw_minimap(screen, font);
        self.draw_extra_tab(screen, font);
        if let Some((title, line)) = self
            .tutorial_step
            .and_then(rs2009_protocol::tutorial::objective)
        {
            if self.dialogue.is_none() && !self.chat_open && self.speech.is_empty() {
                let [x, y, w, h] = hud_icons::chat_content_rect(
                    self.chat_rect(screen.width as i32, screen.height as i32),
                );
                crate::app::draw_stone_panel(screen, [x, y, w, h]);
                screen.fill_rect(x + 6, y + 6, w - 12, h - 12, pack(216, 196, 155));
                crate::app::draw_centered(
                    screen,
                    font,
                    x + w / 2,
                    y + 13,
                    15,
                    pack(15, 28, 122),
                    title,
                );
                let mut line = line;
                for row in 0..5 {
                    let fit = font.fit_prefix(13, false, line, w - 26);
                    let end = if fit.len() < line.len() {
                        fit.rfind(' ').unwrap_or(fit.len())
                    } else {
                        fit.len()
                    };
                    crate::app::draw_centered(
                        screen,
                        font,
                        x + w / 2,
                        y + 35 + row * 15,
                        13,
                        pack(36, 25, 15),
                        &line[..end],
                    );
                    line = line[end..].trim_start();
                    if line.is_empty() {
                        break;
                    }
                }
            }
            if self.tutorial_step == Some(0) {
                self.setup
                    .draw(screen, font, &mut self.sprites, &mut self.models);
            }
        }
        self.draw_exchange(screen, font);
        self.draw_menu(screen, font);
    }

    /// Draws the interactive overlays: dialogue box, shop, bank, journal.
    fn draw_overlays(&mut self, screen: &mut Screen, font: &mut Font) {
        let w = screen.width as i32;
        let h = screen.height as i32;
        // dialogue box (bottom centre)
        if let Some(view) = &self.dialogue {
            let rows = view.options.len().max(2);
            let ((dx, dy, dw, dh), first_row) = self.dialogue_geometry(w, h, rows);
            screen.blend_rect(dx, dy, dw, dh, BLACK, 220);
            screen.rect_outline(dx, dy, dw, dh, GOLD);
            font.draw(screen, dx + 10, dy + 8, 15, GOLD, true, &view.name);
            let mut line = view.line.as_str();
            let lines = if first_row > 54 { 4 } else { 2 };
            for row in 0..lines {
                let fit = font.fit_prefix(14, false, line, dw - 20);
                let end = if fit.len() < line.len() {
                    fit.rfind(' ').unwrap_or(fit.len())
                } else {
                    fit.len()
                };
                font.draw(
                    screen,
                    dx + 10,
                    dy + 27 + 14 * row,
                    14,
                    WHITE,
                    false,
                    &line[..end],
                );
                line = line[end..].trim_start();
                if line.is_empty() {
                    break;
                }
            }
            let mut oy = dy + first_row;
            for (i, option) in view.options.iter().enumerate() {
                font.draw(
                    screen,
                    dx + 14,
                    oy,
                    13,
                    CYAN,
                    false,
                    &format!("{}. {}", i + 1, option),
                );
                oy += 16;
            }
            if view.options.is_empty() {
                font.draw(
                    screen,
                    dx + 14,
                    oy,
                    13,
                    GRAY,
                    false,
                    "Click here to continue",
                );
            }
        }
        // shop panel — the real interface 60 frame behind the rows (#57)
        if let Some((_, entries)) = self.shop.clone() {
            let (x, y, bw, _bh) = Self::bank_rect(w);
            let real_frame = self.sprites.has_cache() && self.ifaces.is_loaded();
            if real_frame {
                self.draw_real_frame(screen, font, 60, x - 14, y - 25);
            } else {
                screen.blend_rect(x, y, bw, 300, BLACK, 220);
                screen.rect_outline(x, y, bw, 300, GOLD);
            }
            if self.cape_offer().is_some() {
                self.draw_cape_shop(screen, font, &entries[0], x, y, bw);
            } else {
                let title_y = if real_frame { y + 6 } else { y + 6 };
                font.draw(screen, x + 10, title_y, 14, GOLD, true, "Shop");
                font.draw(
                    screen,
                    x + 10,
                    y + 296 - 14,
                    11,
                    GRAY,
                    false,
                    "click buy 1 | right side x10 | click pack to sell",
                );
                let mut ry = y + 26;
                for entry in entries.iter().take(12) {
                    self.item_icons.draw(
                        screen,
                        font,
                        entry.item_id,
                        entry.amount,
                        &entry.name,
                        [x + 8, ry - 3, 24, 22],
                        false,
                    );
                    let label = format!(
                        "{} x{} — {}gp",
                        first_word(&entry.name),
                        entry.amount,
                        entry.price
                    );
                    let out = if entry.amount == 0 {
                        (DARK, format!("{} (sold out)", label))
                    } else {
                        (WHITE, label)
                    };
                    let label = font.fit_prefix(13, false, &out.1, bw - 44);
                    font.draw(screen, x + 36, ry, 13, out.0, false, label);
                    ry += 22;
                }
            }
        }
        // incoming trade request prompt
        if let Some(from) = &self.trade_request {
            let (x, y, pw, ph) = Self::trade_request_rect(w);
            screen.blend_rect(x, y, pw, ph, BLACK, 235);
            screen.rect_outline(x, y, pw, ph, GOLD);
            font.draw(screen, x + 10, y + 8, 14, GOLD, true, "Trade Request");
            font.draw(
                screen,
                x + 10,
                y + 36,
                13,
                WHITE,
                false,
                &format!("{from} wishes to trade with you."),
            );
            screen.fill_rect(x + 40, y + 95, 120, 28, 0x1F_6B_2F);
            screen.rect_outline(x + 40, y + 95, 120, 28, GREEN);
            font.draw(screen, x + 78, y + 100, 13, WHITE, true, "Accept");
            screen.fill_rect(x + 220, y + 95, 120, 28, 0x6B_1F_1F);
            screen.rect_outline(x + 220, y + 95, 120, 28, RED);
            font.draw(screen, x + 255, y + 100, 13, WHITE, true, "Decline");
        }
        // trade screen
        if let Some(view) = self.trade.clone() {
            let (x, y, pw, ph) = Self::trade_rect(w);
            screen.blend_rect(x, y, pw, ph, BLACK, 235);
            screen.rect_outline(x, y, pw, ph, GOLD);
            font.draw(
                screen,
                x + 10,
                y + 8,
                14,
                GOLD,
                true,
                &format!("Trading with {}", view.partner),
            );
            let stage_text = if view.stage == 1 {
                "Confirm your offer. Any change returns both players to the offer screen."
            } else {
                "Click a pack item to offer it. Click your offer to take it back."
            };
            font.draw(screen, x + 10, y + 30, 11, GRAY, false, stage_text);
            font.draw(screen, x + 12, y + 48, 12, CYAN, true, "Your offer");
            font.draw(screen, x + 272, y + 48, 12, CYAN, true, "Their offer");
            for (column, items) in [(x + 12, &view.my_offers), (x + 272, &view.their_offers)] {
                let mut ry = y + 64;
                for (i, item) in items.iter().take(9).enumerate() {
                    let label = if item.amount > 1 {
                        format!("{}. {} x{}", i + 1, first_word(&item.name), item.amount)
                    } else {
                        format!("{}. {}", i + 1, first_word(&item.name))
                    };
                    font.draw(screen, column, ry, 12, WHITE, false, &label);
                    ry += 20;
                }
            }
            let my_state = if view.my_accepted {
                "You accepted"
            } else {
                "Waiting for you"
            };
            let their_state = if view.their_accepted {
                "They accepted"
            } else {
                "Waiting for them"
            };
            font.draw(screen, x + 12, y + ph - 58, 11, GRAY, false, my_state);
            font.draw(screen, x + 272, y + ph - 58, 11, GRAY, false, their_state);
            let ((accept_x, button_y), (decline_x, _)) = Self::trade_buttons(x, y, ph);
            screen.fill_rect(accept_x, button_y, 100, 26, 0x1F_6B_2F);
            screen.rect_outline(accept_x, button_y, 100, 26, GREEN);
            let accept_label = if view.stage == 1 { "Confirm" } else { "Accept" };
            font.draw(
                screen,
                accept_x + 26,
                button_y + 5,
                12,
                WHITE,
                true,
                accept_label,
            );
            screen.fill_rect(decline_x, button_y, 100, 26, 0x6B_1F_1F);
            screen.rect_outline(decline_x, button_y, 100, 26, RED);
            font.draw(
                screen,
                decline_x + 24,
                button_y + 5,
                12,
                WHITE,
                true,
                "Decline",
            );
        }
        if self.bank_open {
            self.draw_bank(screen, font);
        }
        if self.music_open {
            self.draw_music(screen, font);
        }
        // quest journal
        if self.quest_open && self.quests_diary.open {
            self.draw_diaries(screen, font);
        } else if self.quest_open {
            self.draw_journal(screen, font);
        }
        if self.skills_open {
            self.draw_skills_panel(screen, font);
        }
        if self.equipment_open {
            self.draw_equipment_panel(screen, font);
        }
        if self.price_open {
            self.draw_price_panel(screen, font);
        }
        if self.notes_open {
            self.draw_notes_panel(screen, font);
        }
        self.draw_level_up(screen, font);
    }

    fn minimap_origin(screen_w: i32) -> (i32, i32) {
        (screen_w - MINIMAP_SIZE - 7, MINIMAP_TOP)
    }

    /// The minimap: terrain colours around the player + entity dots.
    /// Clicking it walks (the app layer calls [`Self::minimap_click`]).
    fn draw_minimap(&mut self, screen: &mut Screen, font: &mut Font) {
        let (mx, my) = self.map_origin(screen.width as i32);
        let (px, py) = (self.player.x as i32, self.player.y as i32);
        let half = MINIMAP_SIZE / 2 / MINIMAP_SCALE;

        let plane = self.player.plane;
        for row in 0..half * 2 {
            for col in 0..half * 2 {
                if (col - half).pow(2) + (row - half).pow(2) >= (half - 1).pow(2) {
                    continue;
                }
                let (wx, wy) = (px + col - half, py + half - row);
                if wx < 0 || wy < 0 {
                    continue;
                }
                let (r, g, b) = self.map.tile_color(wx as u16, wy as u16, plane);
                let sx = mx + col * MINIMAP_SCALE;
                let sy = my + row * MINIMAP_SCALE;
                screen.fill_rect(sx, sy, MINIMAP_SCALE, MINIMAP_SCALE, pack(r, g, b));
            }
        }
        let dot_origin = |x: u16, y: u16| {
            let (col, row) = (x as i32 - px + half, py - y as i32 + half);
            let range = 0..half * 2;
            (range.contains(&col)
                && range.contains(&row)
                && (col - half).pow(2) + (row - half).pow(2) < (half - 1).pow(2))
            .then_some((mx + col * MINIMAP_SCALE + 1, my + row * MINIMAP_SCALE + 1))
        };
        // Original mapdots children 0 (item) and 1 (NPC). Match the map's
        // tile centers, not the top-left corner of the four-pixel cell.
        for npc in self.npcs.values().filter(|npc| npc.plane == plane) {
            if let Some((sx, sy)) = dot_origin(npc.x, npc.y) {
                if !self
                    .sprites
                    .draw_centered_named(screen, "mapdots", 1, sx + 1, sy + 1)
                {
                    screen.fill_rect(sx, sy, 2, 2, GOLD);
                }
            }
        }
        for item in self.ground_items.iter().filter(|item| item.plane == plane) {
            if let Some((sx, sy)) = dot_origin(item.x, item.y) {
                if !self
                    .sprites
                    .draw_centered_named(screen, "mapdots", 0, sx + 1, sy + 1)
                {
                    screen.fill_rect(sx, sy, 2, 2, RED);
                }
            }
        }
        if let Some(step) = self.objective().filter(|_| plane == 0) {
            let dx = (i32::from(step.x) - px) as f32;
            let dy = (py - i32::from(step.y)) as f32;
            let scale = (MINIMAP_SCALE as f32).min(62.0 / dx.hypot(dy).max(1.));
            let x = mx + MINIMAP_SIZE / 2 + (dx * scale).round() as i32;
            let y = my + MINIMAP_SIZE / 2 + (dy * scale).round() as i32;
            screen.rect_outline(x - 4, y - 4, 9, 9, BLACK);
            screen.rect_outline(x - 3, y - 3, 7, 7, CYAN);
        }
        screen.fill_rect(
            mx + MINIMAP_SIZE / 2 - 1,
            my + MINIMAP_SIZE / 2 - 1,
            3,
            3,
            WHITE,
        );
        let compass = self.options.fixed.then_some(self.fixed_frame.compass);
        hud_icons::draw_map_frame(&mut self.sprites, screen, (mx, my), compass);
        let rect @ [x, y, w, h] = self.map_button_rect(screen.width as i32);
        if !self.options.fixed
            || !self
                .fixed_frame
                .map_art
                .is_some_and(|id| self.sprites.draw_pack(screen, id, 0, x, y))
        {
            crate::app::draw_stone_panel(screen, rect);
            crate::app::draw_centered(screen, font, x + w / 2, y + (h - 15) / 2, 11, GOLD, "Map");
        }
        use rs2009_protocol::packets::skill_id;
        for (orb, value, percent, filled_height, enabled) in [
            (
                Orb::Health,
                self.player.hitpoints_level,
                hud_icons::resource_percent(
                    self.player.hitpoints_level,
                    self.skills[skill_id::HITPOINTS].xp,
                ),
                hud_icons::resource_fill_height(
                    self.player.hitpoints_level,
                    self.skills[skill_id::HITPOINTS].xp,
                ),
                false,
            ),
            (
                Orb::Prayer,
                self.skills[skill_id::PRAYER].level,
                hud_icons::resource_percent(
                    self.skills[skill_id::PRAYER].level,
                    self.skills[skill_id::PRAYER].xp,
                ),
                hud_icons::resource_fill_height(
                    self.skills[skill_id::PRAYER].level,
                    self.skills[skill_id::PRAYER].xp,
                ),
                false,
            ),
            (
                Orb::Run,
                self.run_energy,
                self.run_energy,
                31,
                self.run_enabled,
            ),
            (
                Orb::Summoning,
                self.skills[skill_id::SUMMONING].level,
                hud_icons::resource_percent(
                    self.skills[skill_id::SUMMONING].level,
                    self.skills[skill_id::SUMMONING].xp,
                ),
                hud_icons::resource_fill_height(
                    self.skills[skill_id::SUMMONING].level,
                    self.skills[skill_id::SUMMONING].xp,
                ),
                false,
            ),
        ] {
            if orb == Orb::Summoning && !self.tab_available(48) {
                continue;
            }
            let rect = self.orb_rect(orb, screen.width as i32);
            hud_icons::draw_orb(
                &mut self.sprites,
                screen,
                font,
                orb,
                rect,
                value,
                percent,
                filled_height,
                enabled,
            );
        }
    }

    pub(crate) fn status_orb_hit(&self, width: i32, mouse: (f32, f32)) -> bool {
        [Orb::Health, Orb::Prayer, Orb::Summoning]
            .into_iter()
            .any(|orb| {
                (orb != Orb::Summoning || self.tab_available(48))
                    && crate::app::hit_rect(self.orb_rect(orb, width), mouse)
            })
    }

    /// Maps a minimap click to a walk target (None when outside the map).
    pub fn minimap_click(&self, screen_w: i32, sx: f32, sy: f32) -> Option<(u16, u16)> {
        if crate::app::hit_rect(self.map_button_rect(screen_w), (sx, sy)) {
            return None;
        }
        if self.options.fixed
            && (crate::app::hit_rect(self.fixed_frame.compass, (sx, sy))
                || self.status_orb_hit(screen_w, (sx, sy))
                || crate::app::hit_rect(self.orb_rect(Orb::Run, screen_w), (sx, sy)))
        {
            return None;
        }
        let (mx, my) = self.map_origin(screen_w);
        let (sx, sy) = (sx as i32, sy as i32);
        if !(mx..mx + MINIMAP_SIZE).contains(&sx) || !(my..my + MINIMAP_SIZE).contains(&sy) {
            return None;
        }
        let radius = MINIMAP_SIZE / 2;
        if (sx - mx - radius).pow(2) + (sy - my - radius).pow(2) >= radius.pow(2) {
            return None;
        }
        let half = MINIMAP_SIZE / 2 / MINIMAP_SCALE;
        let tx = (sx - mx) / MINIMAP_SCALE - half;
        let ty = half - (sy - my) / MINIMAP_SCALE;
        let (wx, wy) = (self.player.x as i32 + tx, self.player.y as i32 + ty);
        Some((u16::try_from(wx).ok()?, u16::try_from(wy).ok()?))
    }

    fn draw_hud(&mut self, screen: &mut Screen, font: &mut Font) {
        if let Some(view) = self.tears_view {
            screen.blend_rect(10, 35, 255, 90, BLACK, 220);
            font.draw(screen, 20, 42, 15, GOLD, false, "Tears of Guthix");
            font.draw(
                screen,
                20,
                64,
                13,
                WHITE,
                false,
                &format!(
                    "Time {:.1}s    Tears {}",
                    f32::from(view.ticks) * 0.6,
                    view.tears
                ),
            );
            font.draw(
                screen,
                20,
                84,
                12,
                CYAN,
                false,
                "Blue adds tears. Green removes tears.",
            );
            for (i, state) in view.streams.iter().enumerate() {
                let color = match state {
                    1 => CYAN,
                    2 => GREEN,
                    _ => GRAY,
                };
                screen.blend_rect(20 + i as i32 * 25, 106, 16, 8, color, 255);
            }
        }
        let w = screen.width as i32;
        let h = screen.height as i32;

        if self.show_debug {
            let status = format!(
                "{} FPS | {}, {} p{}",
                self.fps, self.player.x, self.player.y, self.player.plane
            );
            screen.blend_rect(4, 4, 260, 22, BLACK, 200);
            font.draw(screen, 10, 7, 13, WHITE, false, &status);
        }
        if self.options.fixed {
            self.fixed_frame.draw(&mut self.sprites, screen);
        }
        let chat_rect = self.chat_rect(w, h);
        self.draw_whispers(screen, font, chat_rect);
        hud_icons::draw_chatbox(
            &mut self.sprites,
            screen,
            font,
            chat_rect,
            &mut self.chat,
            self.mouse,
            self.social.view.privacy,
        );
        let [chat_x, chat_y, chat_w, _] = hud_icons::chat_content_rect(chat_rect);
        for (row, line) in self.chat.visible().rev().take(8).enumerate() {
            let y = chat_y + 98 - row as i32 * 14;
            let line = font.fit_prefix(13, false, line, (chat_w - 22).max(0));
            font.draw(screen, chat_x + 3, y, 13, BLACK, false, line);
        }

        let prompt = if self.chat_open {
            format!("> {}_", self.chat_input)
        } else {
            "Press Enter to chat".to_string()
        };
        // The input row has 16 pixels including descenders and the caret.
        let prompt = font.fit_prefix(12, false, &prompt, (chat_w - 6).max(0));
        font.draw(
            screen,
            chat_x + 3,
            chat_y + 114,
            12,
            if self.chat_open {
                BLACK
            } else {
                pack(50, 40, 30)
            },
            false,
            prompt,
        );
        self.draw_tabs(screen, font);
    }

    /// Renders a real interface group's frame at `origin` — sprites, text
    /// and layout from the cache definitions (the bank's 762, the shop's
    /// 60). Rows are drawn on top by the caller.
    fn draw_real_frame(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        group: i32,
        ox: i32,
        oy: i32,
    ) {
        let store = &self.ifaces;
        let sprites = &mut self.sprites;
        let mut ctx = crate::ifaces::WidgetDraw {
            store,
            group,
            overrides: &|_, _| None,
            colors: &|_, _| None,
            sprites: Some(sprites),
        };
        crate::ifaces::draw_interface(screen, font, &mut ctx, (ox, oy));
    }
}

/// Darkened tile edge color for the subtle grid.
fn blend_rect_alpha(alpha: f32, r: u8, g: u8, b: u8) -> u32 {
    let f = 1.0 - alpha;
    pack(
        (r as f32 * f) as u8,
        (g as f32 * f) as u8,
        (b as f32 * f) as u8,
    )
}

/// The first word of an item name (fits the panel cells).
fn first_word(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Screen;

    fn state() -> GameState {
        GameState::new(None, "Test".into(), "tester".into())
    }

    #[test]
    fn curse_of_zaros_snapshot_resets_on_session_and_items_offer_equip() {
        let mut game = state();
        let view = rs2009_protocol::packets::CurseOfZarosView {
            path: 2,
            spoken: 31,
        };
        game.handle_event(SessionEvent::CurseOfZarosView(view));
        assert_eq!(game.curse_of_zaros_view, view);
        for id in [552, 4250, 4657, 6106, 6107, 6108, 6109, 6110, 6111] {
            assert_eq!(
                item_action_for(id),
                rs2009_protocol::packets::item_action::EQUIP
            );
        }
        game.handle_event(SessionEvent::Disconnected("closed".into()));
        assert_eq!(game.curse_of_zaros_view, Default::default());
    }

    #[test]
    fn npc_hits_preserve_simultaneous_packets_expire_and_reset_on_new_life() {
        let mut game = state();
        let hit = rs2009_protocol::packets::NpcHit {
            index: 7,
            npc_id: 1,
            generation: 8,
            serial: 17,
            x: game.player.x,
            y: game.player.y,
            plane: game.player.plane,
            primary: (2, 2),
            secondary: None,
            health: 200,
        };
        game.handle_event(SessionEvent::NpcUpdate(NpcView {
            index: 7,
            npc_id: 1,
            x: hit.x,
            y: hit.y,
            plane: hit.plane,
            hp_pct: 80,
            talkable: 0,
        }));
        game.handle_event(SessionEvent::NpcHit(hit));
        let melee = rs2009_protocol::packets::NpcHit {
            serial: 18,
            primary: (3, 1),
            secondary: Some((4, 1)),
            ..hit
        };
        game.handle_event(SessionEvent::NpcHit(melee));
        assert_eq!(
            game.visible_npc_hits(7).collect::<Vec<_>>(),
            vec![(2, 2), (3, 1), (4, 1)]
        );
        game.handle_event(SessionEvent::NpcHit(melee));
        assert_eq!(game.visible_npc_hits(7).count(), 3);
        game.handle_event(SessionEvent::NpcSequence(
            rs2009_protocol::packets::NpcSequence {
                index: 7,
                npc_id: 1,
                generation: 8,
                sequence: u16::MAX,
                delay: 0,
                x: hit.x,
                y: hit.y,
                plane: hit.plane,
                death: false,
            },
        ));
        assert_eq!(
            game.visible_npc_hits(7).collect::<Vec<_>>(),
            vec![(2, 2), (3, 1), (4, 1)],
            "same-life animation updates retain visible impacts"
        );
        game.npc_hits.get_mut(&7).unwrap()[0].1 =
            std::time::Instant::now() - std::time::Duration::from_millis(1201);
        assert_eq!(
            game.visible_npc_hits(7).collect::<Vec<_>>(),
            vec![(3, 1), (4, 1)]
        );
        game.handle_event(SessionEvent::NpcHit(rs2009_protocol::packets::NpcHit {
            serial: 19,
            primary: (1, 1),
            ..hit
        }));
        assert_eq!(game.npc_hits[&7].len(), 2);
        game.handle_event(SessionEvent::NpcSequence(
            rs2009_protocol::packets::NpcSequence {
                index: 7,
                npc_id: 1,
                generation: 9,
                sequence: u16::MAX,
                delay: 0,
                x: hit.x,
                y: hit.y,
                plane: hit.plane,
                death: false,
            },
        ));
        assert_eq!(game.visible_npc_hits(7).count(), 0);
        game.handle_event(SessionEvent::NpcHit(rs2009_protocol::packets::NpcHit {
            serial: 20,
            generation: 9,
            ..hit
        }));
        assert_eq!(game.visible_npc_hits(7).collect::<Vec<_>>(), vec![(2, 2)]);
    }

    #[test]
    fn npc_hits_are_explicit_deduplicated_and_clear_on_departure() {
        let mut game = state();
        let hit = rs2009_protocol::packets::NpcHit {
            index: 7,
            npc_id: 1,
            generation: 8,
            serial: 17,
            x: game.player.x,
            y: game.player.y,
            plane: game.player.plane,
            primary: (0, 0),
            secondary: Some((2, 2)),
            health: 127,
        };
        game.handle_event(SessionEvent::NpcUpdate(NpcView {
            index: 7,
            npc_id: 1,
            x: hit.x,
            y: hit.y,
            plane: hit.plane,
            hp_pct: 40,
            talkable: 0,
        }));
        assert!(game.npc_hits.is_empty(), "HP snapshots never create hits");
        game.handle_event(SessionEvent::NpcHit(hit));
        assert_eq!(game.npc_hits[&7][0].0, hit);
        let at = game.npc_hits[&7][0].1;
        game.handle_event(SessionEvent::NpcHit(hit));
        assert_eq!(game.npc_hits[&7][0].1, at);
        game.handle_event(SessionEvent::NpcHit(rs2009_protocol::packets::NpcHit {
            generation: 7,
            serial: 18,
            ..hit
        }));
        assert_eq!(game.npc_hits[&7][0].1, at);
        game.handle_event(SessionEvent::NpcRemove(7));
        game.handle_event(SessionEvent::NpcHit(rs2009_protocol::packets::NpcHit {
            serial: 18,
            ..hit
        }));
        assert!(game.npc_hits.is_empty());
        game.handle_event(SessionEvent::Disconnected("test".into()));
        assert!(game.npc_hit_serials.is_empty());
    }

    #[test]
    fn digsite_snapshot_reset_and_inventory_actions() {
        let mut game = state();
        let view = rs2009_protocol::packets::DigsiteView {
            requested: 7,
            answers: [7, 7, 5],
            flags: 63,
        };
        game.handle_event(SessionEvent::DigsiteView(view));
        assert_eq!(game.digsite_view, view);
        assert_eq!(item_action_label(679), "Search");
        for id in [679, 682, 683, 691, 692, 693, 696, 699, 711] {
            assert_eq!(
                item_action_for(id),
                rs2009_protocol::packets::item_action::READ
            );
        }
        game.handle_event(SessionEvent::Disconnected("closed".into()));
        assert_eq!(game.digsite_view, Default::default());
    }
    #[test]
    fn golem_journal_snapshot_resets_on_session_and_books_offer_read() {
        let mut game = state();
        let view = rs2009_protocol::packets::GolemView {
            clay_used: 4,
            flags: 127,
            rotations: [1, 1, 0, 0],
        };
        game.handle_event(SessionEvent::GolemView(view));
        assert_eq!(game.golem_view, view);
        assert_eq!(
            item_action_for(4615),
            rs2009_protocol::packets::item_action::READ
        );
        assert_eq!(
            item_action_for(4616),
            rs2009_protocol::packets::item_action::READ
        );
        game.handle_event(SessionEvent::Disconnected("closed".into()));
        assert_eq!(game.golem_view, Default::default());
    }

    #[test]
    fn tears_scoreboard_tracks_server_and_clears_across_sessions() {
        let mut game = state();
        let view = rs2009_protocol::packets::TearsView {
            active: true,
            ticks: 58,
            tears: 12,
            streams: [0, 1, 2, 0, 1, 2, 0, 1, 2],
        };
        game.handle_event(SessionEvent::TearsView(view));
        assert_eq!(game.tears_view, Some(view));
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        game.draw_hud(&mut screen, &mut font);
        game.handle_event(SessionEvent::TearsView(
            rs2009_protocol::packets::TearsView {
                active: false,
                ..view
            },
        ));
        assert!(game.tears_view.is_none());
        for event in [
            SessionEvent::Disconnected("closed".into()),
            SessionEvent::LoginOk {
                message: String::new(),
                rights: 0,
            },
        ] {
            game.handle_event(SessionEvent::TearsView(view));
            game.handle_event(event);
            assert!(game.tears_view.is_none());
        }
    }

    #[test]
    fn ranged_combat_panel_uses_authoritative_energy_and_stance() {
        let mut game = state();
        game.extra_tab = Some(rs2009_protocol::tutorial::tab::COMBAT);
        let [x, y, _, _] = GameState::extra_tab_rect(765, 503);
        for (row, command) in [
            (0, "::stance accurate"),
            (1, "::stance rapid"),
            (2, "::stance longrange"),
            (4, "::special"),
        ] {
            assert_eq!(
                game.click_extra_tab(765, 503, ((x + 13) as f32, (y + 41 + 26 * row) as f32)),
                (true, Some(Command::Chat(command.into())))
            );
        }
        assert!(!game.combat_settings.armed);
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        game.handle_event(SessionEvent::CombatSettings(
            rs2009_protocol::packets::CombatSettings {
                energy: 45,
                armed: true,
                stance: rs2009_protocol::packets::Stance::Rapid,
            },
        ));
        game.draw_extra_tab(&mut screen, &mut font);
        assert_eq!(
            screen.buf[(y as usize + 139) * 765 + x as usize + 10],
            pack(14, 126, 45)
        );
        assert_eq!(
            screen.buf[(y as usize + 139) * 765 + x as usize + 180],
            pack(66, 30, 24)
        );
        assert_eq!(WornBonuses::sum([9185, 9144]).ranged_strength, 115);
    }

    #[test]
    fn events_update_state() {
        let mut s = state();
        s.handle_event(SessionEvent::Region {
            x: 3230,
            y: 3225,
            plane: 0,
        });
        assert_eq!((s.player.x, s.player.y), (3230, 3225));
        assert_eq!(s.camera.center_x as u16, 3230);
        s.handle_event(SessionEvent::PlayerPos {
            x: 3231,
            y: 3226,
            plane: 0,
        });
        assert_eq!(s.player.x, 3231);
        s.handle_event(SessionEvent::Skill {
            skill: 0,
            level: 5,
            xp: 100,
        });
        assert_eq!(s.player.attack_level, 5);
        s.handle_event(SessionEvent::RunEnergy(42));
        assert_eq!(s.run_energy, 42);
        s.handle_event(SessionEvent::Message("hello".into()));
        assert_eq!(s.chat.back().unwrap(), "hello");
    }

    #[test]
    fn npc_snapshots_do_not_select_actions_and_explicit_sequences_use_original_frames() {
        use crate::audio::effects::tests::{bork_sequence, npc_action, npc_view, NpcCache};
        let fixture = NpcCache::new(&[(8754, bork_sequence(8754)), (8756, bork_sequence(8756))]);
        let mut game = GameState::new(Some(&fixture.dir), String::new(), String::new());
        let mut view = npc_view();
        game.handle_event(SessionEvent::NpcList(vec![view]));
        for hp in [50, 0, 100] {
            view.hp_pct = hp;
            game.handle_event(SessionEvent::NpcUpdate(view));
            assert_eq!(game.npc_anims[&7].action.id(), None);
        }
        game.handle_event(SessionEvent::NpcSequence(npc_action(8754, false)));
        assert_eq!(game.npc_anims[&7].action.id(), Some(8754));
        let mut death = npc_action(8756, true);
        death.delay = 2;
        game.handle_event(SessionEvent::NpcSequence(death));
        game.handle_event(SessionEvent::NpcRemove(7));
        assert!(!game.npcs.contains_key(&7));
        assert_eq!(game.npc_corpses[&7].life.generation, death.generation);
        assert_eq!(game.npc_corpses[&7].view.x, death.x);
        game.frame_delta_ms = 600.;
        game.marker_mesh();
        assert_eq!(
            game.npc_anims[&7].action.visible_frame(),
            Some((9, (2160 << 16) | 238))
        );
        game.handle_event(SessionEvent::NpcUpdate(view));
        assert!(game.npc_corpses.is_empty());
        assert_eq!(game.npc_anims[&7].action.id(), None);
        game.handle_event(SessionEvent::NpcSequence(death)); // retired life
        assert_eq!(game.npc_anims[&7].action.id(), None);
        let mut next = npc_action(8754, false);
        next.generation += 1;
        game.handle_event(SessionEvent::NpcSequence(next));
        assert_eq!(game.npc_anims[&7].action.id(), Some(8754));
        game.handle_event(SessionEvent::NpcSequence(death));
        assert_eq!(game.npc_anims[&7].action.id(), Some(8754));
        view.npc_id += 1;
        game.handle_event(SessionEvent::NpcUpdate(view));
        assert_eq!(game.npc_anims[&7].action.id(), None);
        game.handle_event(SessionEvent::NpcRemove(7));
        assert!(!game.npc_anims.contains_key(&7));
    }

    #[test]
    fn npc_actions_follow_movement_rules_and_keep_pose_during_delay() {
        use crate::audio::effects::tests::{bork_sequence, npc_action, npc_view, NpcCache};
        for mode in [0, 1, 2] {
            let mut seq = bork_sequence(8754);
            seq.new_movement_mode = mode;
            let pose = rs2009_protocol::model::SeqDef {
                frame_ids: vec![(1 << 16) | 9],
                frame_lengths: vec![20],
                ..Default::default()
            };
            let fixture = NpcCache::new(&[(8754, seq), (819, pose)]);
            let mut game = GameState::new(Some(&fixture.dir), String::new(), String::new());
            let mut view = npc_view();
            game.handle_event(SessionEvent::NpcList(vec![view]));
            let mut action = npc_action(8754, false);
            action.delay = 20;
            game.handle_event(SessionEvent::NpcSequence(action));
            view.x += 1;
            game.handle_event(SessionEvent::NpcUpdate(view));
            let anim = game.npc_anims.get_mut(&7).unwrap();
            anim.update(true, 20., &mut game.models);
            assert_eq!(anim.state, AnimState::Walk);
            assert_eq!(anim.action.id(), if mode == 1 { None } else { Some(8754) });
        }
    }

    #[test]
    fn npc_death_caps_and_session_resets_clear_corpse_and_life_state() {
        use crate::audio::effects::tests::{bork_sequence, npc_action, npc_view, NpcCache};
        let mut seq = bork_sequence(8756);
        seq.frame_lengths = vec![1000; seq.frame_ids.len()];
        seq.replay_offset = Some(seq.frame_ids.len() as u16);
        seq.max_loops = 255;
        let fixture = NpcCache::new(&[(8756, seq)]);
        let mut game = GameState::new(Some(&fixture.dir), String::new(), String::new());
        let death = npc_action(8756, true);
        game.handle_event(SessionEvent::NpcList(vec![npc_view()]));
        game.handle_event(SessionEvent::NpcSequence(death));
        game.handle_event(SessionEvent::NpcRemove(7));
        game.frame_delta_ms = 18001.;
        game.marker_mesh();
        assert!(game.npc_anims.is_empty());
        assert!(game.npc_corpses.is_empty());
        for event in [
            SessionEvent::Disconnected("closed".into()),
            SessionEvent::LoginOk {
                message: String::new(),
                rights: 0,
            },
        ] {
            game.handle_event(event);
            game.handle_event(SessionEvent::NpcList(vec![npc_view()]));
            game.handle_event(SessionEvent::NpcSequence(death));
            assert_eq!(game.npc_anims[&7].action.id(), Some(8756));
            game.handle_event(SessionEvent::NpcRemove(7));
        }
    }

    #[test]
    fn npc_events_update_list() {
        let mut s = state();
        let npc = NpcView {
            index: 1,
            npc_id: 1,
            x: 3223,
            y: 3219,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        };
        s.handle_event(SessionEvent::NpcList(vec![npc]));
        assert!(s.npcs.contains_key(&1));
        let mut hurt = npc;
        hurt.hp_pct = 40;
        s.handle_event(SessionEvent::NpcUpdate(hurt));
        assert_eq!(s.npcs[&1].hp_pct, 40);
        s.handle_event(SessionEvent::NpcRemove(1));
        assert!(!s.npcs.contains_key(&1));
    }

    #[test]
    fn remote_sequences_preserve_local_animation_and_survive_position_updates() {
        let mut s = state();
        let mut bob = rs2009_protocol::packets::NearbyPlayer {
            name: "bob".into(),
            x: 3224,
            y: 3218,
            plane: 0,
            design: Default::default(),
        };
        s.handle_event(SessionEvent::Nearby(vec![bob.clone()]));
        s.handle_event(SessionEvent::PlayerSequence(625));
        s.handle_event(SessionEvent::RemoteSequence("bob".into(), 879));
        assert_eq!(s.player_anim.seq_id, Some(625));
        assert_eq!(s.others["bob"].anim.seq_id, Some(879));
        bob.x += 1;
        s.handle_event(SessionEvent::Nearby(vec![bob]));
        assert_eq!(s.others["bob"].anim.seq_id, Some(879));
        s.handle_event(SessionEvent::RemoteSequence("bob".into(), u16::MAX));
        assert_eq!(s.others["bob"].anim.seq_id, None);
        assert_eq!(s.player_anim.seq_id, Some(625));
        s.handle_event(SessionEvent::Nearby(Vec::new()));
        s.handle_event(SessionEvent::RemoteSequence("bob".into(), 879));
        assert!(s.others.is_empty());
    }

    #[test]
    fn public_speech_draws_once_and_expires_without_hiding_history() {
        let mut s = state();
        s.handle_event(SessionEvent::Region {
            x: 3222,
            y: 3218,
            plane: 0,
        });
        s.handle_event(SessionEvent::Nearby(vec![
            rs2009_protocol::packets::NearbyPlayer {
                name: "bob".into(),
                x: 3224,
                y: 3218,
                plane: 0,
                design: CharacterDesign::default(),
            },
        ]));
        s.handle_event(SessionEvent::Message("bob: hello".into()));
        s.handle_event(SessionEvent::Speech("bob".into(), "hello".into()));
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        s.draw_player_labels(&mut screen, &mut font);
        assert!(screen.buf.iter().any(|&p| p == pack(255, 255, 0)));
        s.frame_delta_ms = 3100.0;
        s.draw(&mut screen, &mut font);
        assert!(s.speech.is_empty());
        assert_eq!(s.chat.len(), 1);
        s.handle_event(SessionEvent::Speech("bob".into(), "bye".into()));
        s.handle_event(SessionEvent::Nearby(Vec::new()));
        assert!(s.others.is_empty() && s.speech.is_empty());
    }

    #[test]
    fn chat_input_flow() {
        let mut s = state();
        s.chat_open = true;
        s.type_char('h');
        s.type_char('i');
        s.type_char('!');
        s.backspace();
        assert_eq!(s.chat_input, "hi");
        let cmd = s.submit_chat().unwrap();
        assert_eq!(cmd, Command::Chat("hi".into()));
        assert!(s.chat_input.is_empty());
        assert!(!s.chat_open);
        assert!(s.submit_chat().is_none(), "empty input sends nothing");
    }

    #[test]
    fn chat_input_paints_inside_the_frame_above_the_channel_footer() {
        let mut s = state();
        let mut font = Font::embedded();
        s.chat_open = true;
        for (width, height) in [(640, 480), (1024, 768)] {
            let mut before = Screen::new(width as usize, height as usize);
            s.chat_input.clear();
            s.draw_hud(&mut before, &mut font);
            let mut after = Screen::new(width as usize, height as usize);
            s.chat_input = "Typing gyp _ chat text".repeat(4);
            s.draw_hud(&mut after, &mut font);
            let [x, y, w, h] = hud_icons::chat_content_rect(s.chat_rect(width, height));
            let mut changed = 0;
            for (index, (a, b)) in before.buf.iter().zip(&after.buf).enumerate() {
                if a != b {
                    changed += 1;
                    let (px, py) = ((index % before.width) as i32, (index / before.width) as i32);
                    assert!((x..x + w).contains(&px));
                    assert!((y + 114..y + h).contains(&py));
                }
            }
            assert!(changed > 20, "typed input remains visible");
            assert!(y + h < height - GameState::TAB_STRIP_H - 23);
        }
    }

    #[test]
    fn click_walks_to_tile() {
        let mut s = state();
        // camera centered on the player: clicking bottom-right of center
        let cmd = s
            .click(640.0, 480.0, 320.0 + 40.0, 240.0 + 20.0, false)
            .unwrap();
        match cmd {
            Command::Walk { x, y, run } => {
                assert!(!run);
                assert_eq!((x, y), (3222 + 1, 3218 + 0));
            }
            other => panic!("expected walk, got {other:?}"),
        }
        assert_eq!(s.click_marker, Some((3223, 3218)));
    }

    #[test]
    fn click_on_npc_attacks() {
        let mut s = state();
        s.npcs.insert(
            7,
            NpcView {
                index: 7,
                npc_id: 1,
                x: 3223,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: 0,
            },
        );
        let (nx, ny) = s.camera.world_to_screen(640.0, 480.0, 3223, 3218);
        let cmd = s.click(640.0, 480.0, nx, ny, false).unwrap();
        assert_eq!(cmd, Command::AttackNpc(7));
    }

    #[test]
    fn ground_item_events_update_list() {
        let mut s = state();
        let item = GroundItemView {
            x: 3222,
            y: 3219,
            plane: 0,
            item_id: 526,
            amount: 1,
        };
        s.handle_event(SessionEvent::GroundItemList(vec![item]));
        assert_eq!(s.ground_items.len(), 1);
        let coins = GroundItemView {
            x: 3223,
            y: 3219,
            plane: 0,
            item_id: 995,
            amount: 7,
        };
        s.handle_event(SessionEvent::GroundItemSpawn(coins));
        assert_eq!(s.ground_items.len(), 2);
        s.handle_event(SessionEvent::GroundItemRemove {
            x: 3222,
            y: 3219,
            item_id: 526,
        });
        assert_eq!(
            s.ground_items,
            vec![coins],
            "only the bones tile is removed"
        );
    }

    #[test]
    fn click_on_ground_item_picks_it_up() {
        let mut s = state();
        let item = GroundItemView {
            x: 3223,
            y: 3218,
            plane: 0,
            item_id: 526,
            amount: 1,
        };
        s.handle_event(SessionEvent::GroundItemList(vec![item]));
        let (ix, iy) = s.camera.world_to_screen(640.0, 480.0, 3223, 3218);
        let cmd = s.click(640.0, 480.0, ix, iy, false).unwrap();
        assert_eq!(
            cmd,
            Command::Pickup {
                x: 3223,
                y: 3218,
                item_id: 526
            }
        );
    }

    #[test]
    fn draw_includes_ground_item_pixels() {
        let mut s = state();
        s.ground_items.push(GroundItemView {
            x: 3222,
            y: 3219,
            plane: 0,
            item_id: 526,
            amount: 1,
        });
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    fn item_events_update_panels() {
        let mut s = state();
        let pack = vec![InvItemView {
            slot: 0,
            item_id: 1351,
            amount: 1,
            name: "Bronze axe".into(),
        }];
        let worn = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        s.handle_event(SessionEvent::Inventory(pack.clone()));
        s.handle_event(SessionEvent::Equipment(worn.clone()));
        assert_eq!(s.inventory, pack);
        assert_eq!(s.equipment, worn);
    }

    #[test]
    fn panel_click_equips_drops_and_unequips() {
        let mut s = state();
        let w = 640.0;
        let layout = PackLayout::new(640, 480);
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        // click the first grid cell (row 0, col 0): equip
        let sx = (layout.cells_x() + PackLayout::CELL_W / 2) as f32;
        let sy = (layout.inventory_y() + layout.cell_h / 2) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, sx, sy, false),
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::EQUIP
            })
        );
        // right click the same cell: the item menu opens (#92), and
        // picking its Drop entry fires the drop action
        assert!(s.click_panel(w, 480.0, sx, sy, true).is_none());
        let menu = s.menu.as_ref().expect("right-click opens the item menu");
        let drop_row = menu
            .entries
            .iter()
            .position(|e| e.action_label == "Drop")
            .expect("drop offered");
        let cmd = s.menu_pick(640, 480, sx, sy + 28.0 + drop_row as f32 * 18.0 + 2.0);
        assert_eq!(
            cmd,
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::DROP
            })
        );
        // equipment strip: click the first worn cell unequips
        s.equipment = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        let equipment_y = (layout.equipment_y() + layout.cell_h / 2) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, sx, equipment_y, false),
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP
            })
        );
        // a click outside the panel falls through (None)
        assert_eq!(s.click_panel(w, 480.0, 10.0, 10.0, false), None);
        // closed panel swallows nothing
        s.inv_open = false;
        assert_eq!(s.click_panel(w, 480.0, sx, sy, false), None);
    }

    #[test]
    fn object_events_update_and_clicks() {
        let mut s = state();
        let tree = ObjectView {
            x: 3223,
            y: 3217,
            plane: 0,
            obj_id: 1276,
            depleted: 0,
        };
        s.handle_event(SessionEvent::ObjectList(vec![tree]));
        assert_eq!(s.objects.len(), 1);
        // depletion update flips the state
        let mut stump = tree;
        stump.depleted = 1;
        s.handle_event(SessionEvent::ObjectUpdate(stump));
        assert_eq!(s.objects[0].depleted, 1);
        // clicking a depleted object falls through to walking
        let (tx, ty) = s.camera.world_to_screen(640.0, 480.0, 3223, 3217);
        match s.click(640.0, 480.0, tx, ty, false).unwrap() {
            Command::Walk { .. } => {}
            other => panic!("stump click should walk, got {other:?}"),
        }
        // a healthy tree is clickable
        let mut alive = tree;
        alive.depleted = 0;
        s.handle_event(SessionEvent::ObjectUpdate(alive));
        let cmd = s.click(640.0, 480.0, tx, ty, false).unwrap();
        assert_eq!(cmd, Command::ObjectAction { x: 3223, y: 3217 });
    }

    #[test]
    fn draw_includes_object_pixels() {
        let mut s = state();
        s.objects.push(ObjectView {
            x: 3223,
            y: 3217,
            plane: 0,
            obj_id: 1276,
            depleted: 0,
        });
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    fn walking_pose_outlives_a_single_redraw_and_teleports_do_not_turn() {
        let mut anim = EntityAnim::player();
        assert!(!anim.observe_position(3000, 3000, 0, 16.0));
        assert!(anim.observe_position(3000, 3001, 0, 16.0));
        assert!(anim.observe_position(3000, 3001, 0, 16.0));
        anim.heading.advance(640.0);
        assert_eq!(anim.heading.yaw(), 1024, "north in RT4 angle space");
        assert!(!anim.observe_position(3000, 3001, 0, 600.0));
        assert!(!anim.observe_position(3200, 3200, 0, 16.0));
        assert!(!anim.observe_position(3200, 3201, 1, 16.0));
        anim.heading.advance(1000.0);
        assert_eq!(anim.heading.yaw(), 1024, "teleports keep the previous yaw");
    }

    #[test]
    fn received_steps_and_teleports_cancel_interruptible_actions() {
        for (x, y, plane) in [(3001, 3000, 0), (3200, 3200, 0), (3000, 3000, 1)] {
            let mut anim = EntityAnim::player();
            anim.reset_position(3000, 3000, 0);
            anim.action.request(
                10,
                20,
                std::sync::Arc::new(rs2009_protocol::model::SeqDef {
                    new_movement_mode: 1,
                    ..Default::default()
                }),
            );
            anim.record_position(x, y, plane, false);
            anim.apply_actions(&mut ModelCache::new(None));
            assert_eq!(anim.action.id(), None);
        }
    }

    #[test]
    fn repeated_position_snapshots_preserve_actions_and_step_then_action_order() {
        let mut anim = EntityAnim::player();
        anim.reset_position(3000, 3000, 0);
        anim.action.request(
            10,
            20,
            std::sync::Arc::new(rs2009_protocol::model::SeqDef {
                new_movement_mode: 1,
                ..Default::default()
            }),
        );
        anim.record_position(3000, 3000, 0, false);
        let mut models = ModelCache::new(None);
        anim.apply_actions(&mut models);
        assert_eq!(anim.action.id(), Some(10));
        anim.record_position(3001, 3000, 0, false);
        anim.play_action(11);
        anim.apply_actions(&mut models);
        assert_eq!(anim.action.id(), Some(11));
    }

    #[test]
    fn inventory_last_row_fits_and_is_clickable_at_small_and_default_sizes() {
        let mut s = state();
        s.inventory.push(InvItemView {
            slot: 27,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        });
        let mut font = Font::embedded();
        for (w, h) in [(640, 480), (1024, 732)] {
            let pack = PackLayout::new(w, h);
            assert!(pack.y > MINIMAP_TOP + MINIMAP_SIZE);
            assert!(pack.y + pack.height() < h - GameState::TAB_STRIP_H - 8);
            let (x, y) = (
                pack.cells_x() + 3 * PackLayout::CELL_W,
                pack.inventory_y() + 6 * pack.cell_h,
            );
            let mut screen = Screen::new(w as usize, h as usize);
            s.draw_item_panel(&mut screen, &mut font);
            assert_eq!(screen.buf[(y * w + x) as usize], DARK);
            let (cx, cy) = ((x + 2) as f32, (y + 2) as f32);
            assert_eq!(s.minimap_click(w, cx, cy), None);
            assert_eq!(
                s.click_panel(w as f32, h as f32, cx, cy, false),
                Some(Command::ItemAction {
                    slot: 27,
                    action: item_action::EQUIP,
                })
            );
            // A click just to the left of the grid is not in the first slot.
            assert_eq!(
                s.click_panel(w as f32, h as f32, (pack.cells_x() - 1) as f32, cy, false),
                None
            );
        }
    }

    #[test]
    fn context_menu_near_bottom_right_uses_the_drawn_position() {
        let mut s = state();
        let (wx, wy) = s.camera.screen_to_world(1024.0, 768.0, 1018.0, 762.0);
        s.build_menu(1024.0, 768.0, 1018.0, 762.0);
        let menu = s.menu.as_ref().unwrap();
        let (x, y, mw, mh) = menu.rect(1024, 768);
        assert!(x + mw <= 1024 && y + mh <= 768);
        assert!(x < menu.x && y < menu.y);
        assert_eq!(
            s.menu_pick(
                1024,
                768,
                (x + 6) as f32,
                (y + ContextMenu::HEADER + 2) as f32
            ),
            Some(Command::Walk {
                x: wx,
                y: wy,
                run: false
            })
        );
    }

    #[test]
    fn draw_item_panel_renders_slot_labels() {
        let mut s = state();
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 995,
            amount: 42,
            name: "Coins".into(),
        }];
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    #[ignore = "needs the original 530 cache packaged by the release workflow"]
    fn real_cache_item_art_reaches_inventory_bank_and_shop_cells() {
        let cache = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let cache = std::path::Path::new(&cache);
        let mut game = GameState::new(Some(cache), "Test".into(), "tester".into());
        let items = vec![
            InvItemView {
                slot: 0,
                item_id: 1277,
                amount: 1,
                name: "Bronze sword".into(),
            },
            InvItemView {
                slot: 1,
                item_id: 995,
                amount: 10000,
                name: "Coins".into(),
            },
            InvItemView {
                slot: 2,
                item_id: 1512,
                amount: 20,
                name: "Logs".into(),
            },
        ];
        game.inventory = items.clone();
        game.bank = items.clone();
        game.inv_open = true;
        let shop = Some((
            1,
            items
                .iter()
                .map(|item| ShopEntryView {
                    item_id: item.item_id,
                    amount: item.amount,
                    price: 10,
                    name: item.name.clone(),
                })
                .collect(),
        ));
        for (width, height) in [(640, 480), (1024, 768)] {
            for panel in ["inventory", "bank", "shop"] {
                game.bank_open = panel == "bank";
                game.shop = if panel == "shop" { shop.clone() } else { None };
                let mut art = Screen::new(width, height);
                let mut fallback = Screen::new(width, height);
                let mut font = Font::embedded();
                game.item_icons = crate::item_icons::ItemIcons::new(Some(cache));
                if panel == "inventory" {
                    game.draw_item_panel(&mut art, &mut font);
                } else {
                    game.draw_overlays(&mut art, &mut font);
                }
                game.item_icons = crate::item_icons::ItemIcons::new(None);
                if panel == "inventory" {
                    game.draw_item_panel(&mut fallback, &mut font);
                } else {
                    game.draw_overlays(&mut fallback, &mut font);
                }
                let changed = art
                    .buf
                    .iter()
                    .zip(&fallback.buf)
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(
                    changed > 50,
                    "{panel} {width}x{height} should paint real item art"
                );
                if let Some(dir) = std::env::var_os("RS2009_SCREENSHOTS") {
                    let dir = std::path::Path::new(&dir);
                    std::fs::create_dir_all(dir).unwrap();
                    for (label, screen) in [("art", &art), ("fallback", &fallback)] {
                        let pixels: Vec<u8> = screen
                            .buf
                            .iter()
                            .flat_map(|&pixel| {
                                [
                                    (pixel >> 16) as u8,
                                    (pixel >> 8) as u8,
                                    pixel as u8,
                                    (pixel >> 24) as u8,
                                ]
                            })
                            .collect();
                        image::save_buffer(
                            dir.join(format!("item-{panel}-{width}x{height}-{label}.png")),
                            &pixels,
                            width as u32,
                            height as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn context_menu_builds_and_picks() {
        let mut s = state();
        // an NPC under the cursor (talkable Cook) + a tile + cancel
        s.npcs.insert(
            4,
            NpcView {
                index: 4,
                npc_id: 278,
                x: 3222,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: 1,
            },
        );
        let (nx, ny) = s.camera.world_to_screen(640.0, 480.0, 3222, 3218);
        s.build_menu(640.0, 480.0, nx, ny);
        let menu = s.menu.as_ref().expect("menu built");
        assert!(menu.entries.iter().any(|e| e.action_label == "Talk-to"));
        assert!(menu.entries.iter().any(|e| e.action_label == "Attack"));
        assert!(menu.entries.iter().any(|e| e.action_label == "Walk here"));
        assert_eq!(menu.entries.last().unwrap().action_label, "Cancel");
        // pick "Talk-to" (row 0): the talk command fires and the menu closes
        let cmd = s.menu_pick(640, 480, nx, ny + 30.0);
        assert!(matches!(cmd, Some(Command::NpcTalk(4))));
        assert!(s.menu.is_none(), "picking closes the menu");
    }

    #[test]
    fn troll_stronghold_combat_npc_menus_send_talk_and_pickpocket_actions() {
        for id in [1115, 1116, 1117, 1125, 1128, 1129] {
            let mut s = state();
            s.npcs.insert(
                4,
                NpcView {
                    index: 4,
                    npc_id: id,
                    x: 3222,
                    y: 3218,
                    plane: 0,
                    hp_pct: 100,
                    talkable: 0,
                },
            );
            let (x, y) = s.camera.world_to_screen(640.0, 480.0, 3222, 3218);
            s.build_menu(640.0, 480.0, x, y);
            assert!(s
                .menu
                .as_ref()
                .unwrap()
                .entries
                .iter()
                .any(|e| e.action_label == "Attack"));
            assert_eq!(
                s.menu_pick(640, 480, x, y + 30.0),
                Some(Command::NpcTalk(4))
            );
            s.build_menu(640.0, 480.0, x, y);
            let row = s
                .menu
                .as_ref()
                .unwrap()
                .entries
                .iter()
                .position(|e| e.action_label == "Pickpocket");
            assert_eq!(row.is_some(), matches!(id, 1128 | 1129));
            if let Some(row) = row {
                assert_eq!(
                    s.menu_pick(640, 480, x, y + 30.0 + row as f32 * 18.0),
                    Some(Command::Pickpocket(4))
                );
            }
        }
    }

    #[test]
    fn context_menu_cancel_and_outside_click() {
        let mut s = state();
        s.build_menu(640.0, 480.0, 320.0, 240.0); // empty area: Walk here + Cancel
        let menu = s.menu.as_ref().unwrap();
        let cancel_row = menu
            .entries
            .iter()
            .position(|e| e.action_label == "Cancel")
            .unwrap();
        let cmd = s.menu_pick(
            640,
            480,
            320.0,
            240.0 + 28.0 + cancel_row as f32 * 18.0 + 2.0,
        );
        assert!(cmd.is_none(), "cancel fires nothing");
        assert!(s.menu.is_none());
        // a second menu click outside the box just closes
        s.build_menu(640.0, 480.0, 320.0, 240.0);
        let cmd = s.menu_pick(640, 480, 10.0, 10.0);
        assert!(cmd.is_none());
        assert!(s.menu.is_none());
    }

    #[test]
    fn examine_texts_are_the_real_dump_lines() {
        // verbatim from the upstream npc_configs.json / item_configs.json
        assert_eq!(npc_examine(0), "Servant of the Duke of Lumbridge.");
        assert_eq!(npc_examine(278), "Lumbridge Castle's head cook.");
        assert_eq!(npc_examine(742), "Roar! A dragon!");
        assert_eq!(item_examine(995), "Lovely money!");
        assert_eq!(item_examine(1351), "A woodcutter's hatchet.");
        assert_eq!(
            item_examine(1438),
            "A mysterious power emanates from the talisman..."
        );
        // unknown ids fall back to empty (the caller prints "A {name}.")
        assert_eq!(npc_examine(60000), "");
        assert_eq!(item_examine(60000), "");
        assert_eq!(
            object_examine(1276),
            "One of the most common trees in RuneScape."
        );
        assert_eq!(
            object_examine(2452),
            "There's something behind these roots."
        );
    }

    #[test]
    fn agility_course_and_shortcut_objects_are_wired() {
        // Gnome Stronghold obstacles (#66)
        assert_eq!(object_verb(2295), "Walk-across");
        assert_eq!(object_name(2295), "Log balance");
        assert_eq!(object_verb(2285), "Climb-over");
        assert_eq!(object_name(2285), "Obstacle net");
        assert_eq!(object_verb(35970), "Climb");
        assert_eq!(object_name(35970), "Tree branch");
        assert_eq!(object_verb(2312), "Walk-on");
        assert_eq!(object_name(2312), "Balancing rope");
        assert_eq!(object_verb(2314), "Climb-down");
        assert_eq!(object_name(2315), "Tree branch");
        assert_eq!(object_verb(2286), "Climb-over");
        assert_eq!(object_verb(154), "Squeeze-through");
        assert_eq!(object_name(4058), "Obstacle pipe");
        // shortcuts
        assert_eq!(object_verb(2332), "Cross");
        assert_eq!(object_name(2296), "Log balance");
        assert_eq!(object_verb(11844), "Climb-over");
        assert_eq!(object_name(11844), "Crumbling wall");
        assert_eq!(object_verb(9300), "Jump-over");
        assert_eq!(object_name(9300), "Fence");
        assert_eq!(object_verb(993), "Climb-over");
        assert_eq!(object_name(19222), "Stile");
    }

    #[test]
    fn pickpocket_menu_and_stall_objects_are_wired() {
        // upstream Pickpockets id lists reach the client menu (#70)
        assert!(is_pickpocketable(1)); // Man
        assert!(is_pickpocketable(1714)); // male H.A.M. member
        assert!(is_pickpocketable(21)); // Hero
        assert!(is_pickpocketable(1128)); // Twig
        assert!(is_pickpocketable(1129)); // Berry
        assert!(!is_pickpocketable(0)); // Hans
        assert!(!is_pickpocketable(50)); // King Black Dragon
                                         // stalls use the "Steal-from" verb and their real names
        assert_eq!(object_verb(4706), "Steal-from");
        assert_eq!(object_name(4706), "Vegetable stall");
        assert_eq!(object_verb(14011), "Steal-from");
        assert_eq!(object_name(14011), "Wine stall");
        // thievable chests are searchable
        assert_eq!(object_verb(2566), "Search");
        assert_eq!(object_name(2570), "Chest");
    }

    #[test]
    fn object_menu_uses_the_real_verb() {
        let mut s = state();
        s.objects.push(ObjectView {
            x: 3223,
            y: 3217,
            plane: 0,
            obj_id: 1276, // the tutorial tree
            depleted: 0,
        });
        let (ox, oy) = s.camera.world_to_screen(640.0, 480.0, 3223, 3217);
        s.build_menu(640.0, 480.0, ox, oy);
        let menu = s.menu.as_ref().expect("menu built");
        let chop = menu
            .entries
            .iter()
            .find(|e| e.action_label == "Chop down")
            .expect("the real tree verb");
        assert_eq!(chop.target, "Tree");
        // picking it sends the object action for the tile
        let row = menu
            .entries
            .iter()
            .position(|e| e.action_label == "Chop down")
            .unwrap();
        let cmd = s.menu_pick(640, 480, ox, oy + 28.0 + row as f32 * 18.0 + 2.0);
        assert_eq!(cmd, Some(Command::ObjectAction { x: 3223, y: 3217 }));
        // the examine entry prints the real text
        s.build_menu(640.0, 480.0, ox, oy);
        let menu = s.menu.as_ref().unwrap();
        let ex = menu
            .entries
            .iter()
            .find(|e| e.action_label == "Examine")
            .expect("examine offered for objects");
        match &ex.action {
            MenuAction::Examine(text) => {
                assert_eq!(text, "One of the most common trees in RuneScape.")
            }
            other => panic!("not an examine: {other:?}"),
        }
    }

    #[test]
    fn use_selects_a_target_item() {
        let mut s = state();
        s.inv_open = true;
        s.inventory.push(InvItemView {
            slot: 0,
            item_id: 249, // clean guam
            amount: 1,
            name: "Clean guam".into(),
        });
        s.inventory.push(InvItemView {
            slot: 1,
            item_id: 227, // vial of water
            amount: 1,
            name: "Vial of water".into(),
        });
        // the "Use" option picked slot 0; the next click is its target
        s.using_item = Some(0);
        let layout = PackLayout::new(1024, 768);
        let grid_y = layout.inventory_y();
        let cmd = s.click_panel(
            1024.0,
            768.0,
            (layout.cells_x() + PackLayout::CELL_W) as f32,
            (grid_y + 2) as f32,
            false,
        );
        assert_eq!(cmd, Some(Command::UseItem { used: 0, target: 1 }));
        assert!(s.using_item.is_none(), "the use is consumed by the click");
    }

    #[test]
    fn inventory_right_click_opens_the_item_menu() {
        let mut s = state();
        s.inv_open = true;
        s.inventory.push(InvItemView {
            slot: 0,
            item_id: 1351, // bronze axe: Wear, Drop, Examine
            amount: 1,
            name: "Bronze axe".into(),
        });
        let layout = PackLayout::new(1024, 768);
        let grid_y = layout.inventory_y();
        let sx = layout.cells_x() as f32;
        let sy = (grid_y + 2) as f32;
        let cmd = s.click_panel(1024.0, 768.0, sx, sy, true);
        assert!(cmd.is_none(), "the right-click is handled by the menu");
        let menu = s.menu.as_ref().expect("item menu open");
        assert_eq!(menu.entries[0].action_label, "Wear", "primary option");
        assert!(menu.entries.iter().any(|e| e.action_label == "Drop"));
        let ex = menu
            .entries
            .iter()
            .find(|e| e.action_label == "Examine")
            .unwrap();
        match &ex.action {
            MenuAction::Examine(text) => assert_eq!(text, "A woodcutter's hatchet."),
            other => panic!("not an examine: {other:?}"),
        }
        // picking Drop fires the drop item action
        let drop_row = menu
            .entries
            .iter()
            .position(|e| e.action_label == "Drop")
            .unwrap();
        let cmd = s
            .menu_pick(1024, 768, sx, sy + 28.0 + drop_row as f32 * 18.0 + 2.0)
            .expect("drop command");
        assert_eq!(
            cmd,
            Command::ItemAction {
                slot: 0,
                action: item_action::DROP
            }
        );
    }

    #[test]
    fn talisman_menu_locates_and_the_examine_is_real() {
        let mut s = state();
        s.inv_open = true;
        s.inventory.push(InvItemView {
            slot: 1,
            item_id: 1438, // air talisman
            amount: 1,
            name: "Air talisman".into(),
        });
        let layout = PackLayout::new(1024, 768);
        let grid_y = layout.inventory_y();
        let sx = (layout.cells_x() + PackLayout::CELL_W) as f32; // slot 1: second column
        let sy = (grid_y + 2) as f32;
        let cmd = s.click_panel(1024.0, 768.0, sx, sy, true);
        assert!(cmd.is_none());
        let menu = s.menu.as_ref().expect("menu");
        assert_eq!(menu.entries[0].action_label, "Locate", "talisman verb");
        assert_eq!(item_action_label(1438), "Locate");
    }

    #[test]
    fn hover_kinds_map_the_cursor_targets() {
        let mut s = state();
        // empty world: default
        assert_eq!(s.hover_kind(640.0, 480.0, 320.0, 240.0), HoverKind::Default);
        // a talkable NPC under the cursor
        s.npcs.insert(
            4,
            NpcView {
                index: 4,
                npc_id: 278,
                x: 3222,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: 1,
            },
        );
        let (nx, ny) = s.camera.world_to_screen(640.0, 480.0, 3222, 3218);
        assert_eq!(s.hover_kind(640.0, 480.0, nx, ny), HoverKind::Talk);
        // an object under the cursor
        s.objects.push(ObjectView {
            x: 3225,
            y: 3217,
            plane: 0,
            obj_id: 1276,
            depleted: 0,
        });
        let (ox, oy) = s.camera.world_to_screen(640.0, 480.0, 3225, 3217);
        assert_eq!(s.hover_kind(640.0, 480.0, ox, oy), HoverKind::Object);
    }

    #[test]
    fn tab_strip_hits_and_toggles() {
        let mut s = state();
        let [x0, ty, ..] = GameState::tab_strip_rect(1024, 768);
        let cell = GameState::TAB_W;
        let y = ty + 5;
        // the 4th tab (Inventory) opens/closes the item panel
        let inv_x = x0 as f32 + 4.0 * cell as f32 + 4.0;
        assert_eq!(s.tab_hit(1024, 768, inv_x, y as f32), Some("Inventory"));
        assert!(s.inv_open);
        s.toggle_tab("Inventory");
        assert!(!s.inv_open);
        // quests + music toggles
        s.toggle_tab("Quests");
        assert!(s.quest_open);
        s.toggle_tab("Music");
        assert!(s.music_open);
        // between strips / above it misses
        assert!(s.tab_hit(1024, 768, 4.0, 4.0).is_none());
    }

    #[test]
    fn skills_tab_tracks_live_levels_and_total() {
        let mut s = state();
        assert_eq!(s.total_level(), 33, "level 1 x 23 + hitpoints 10");
        s.handle_event(SessionEvent::Skill {
            skill: 0,
            level: 5,
            xp: 388,
        });
        assert_eq!(s.skill(0).level, 5);
        assert_eq!(s.skill(0).xp, 388);
        assert_eq!(s.total_level(), 37);
        s.toggle_tab("Skills");
        assert!(s.skills_open);
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.buf.iter().any(|p| *p != 0), "skills panel draws");
    }

    #[test]
    fn login_and_restoration_do_not_trigger_a_level_up() {
        let mut s = state();
        for (skill, level, xp) in [
            (0, 80, 1_986_068),
            (5, 3, 388),
            (5, 5, 388),
            (255, 99, 20_000_000),
        ] {
            let packet = SessionEvent::Skill { skill, level, xp };
            assert_eq!(s.level_gain(&packet), None);
            s.handle_event(packet);
            assert_eq!(s.level_up, None);
        }
        let drained = SessionEvent::Skill {
            skill: 5,
            level: 2,
            xp: 512,
        };
        assert_eq!(s.level_gain(&drained), Some((5, 6)));
        s.handle_event(drained);
        assert_eq!(s.level_up, Some((5, 6)));
        assert_eq!(s.skills[5].level, 2);
    }

    #[test]
    fn level_up_sets_the_banner() {
        let mut s = state();
        s.handle_event(SessionEvent::Skill {
            skill: 0,
            level: 1,
            xp: 0,
        });
        assert!(s.level_up.is_none());
        s.handle_event(SessionEvent::Skill {
            skill: 0,
            level: 2,
            xp: 83,
        });
        assert_eq!(s.level_up, Some((0, 2)));
        assert!(s.level_up_ms > 0.0);
    }

    #[test]
    fn equipment_stats_follow_the_worn_items() {
        let mut s = state();
        s.equipment = vec![InvItemView {
            slot: 3,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        assert_eq!(s.worn_bonuses().attack[0], 4, "bronze sword stab");
        assert_eq!(s.worn_bonuses().strength, 5);
        s.equipment.push(InvItemView {
            slot: 5,
            item_id: 1171,
            amount: 1,
            name: "Wooden shield".into(),
        });
        assert_eq!(s.worn_bonuses().defence[0], 4, "shield stab defence");
        s.toggle_tab("Equipment");
        assert!(s.equipment_open);
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.buf.iter().any(|p| *p != 0), "stats panel draws");
    }

    #[test]
    fn price_checker_and_notes_draw() {
        let mut s = state();
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        s.price_open = true;
        s.notes_open = true;
        s.type_char('h');
        s.type_char('i');
        s.notes_newline();
        s.type_char('!');
        assert_eq!(s.notes, "hi\n!");
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.buf.iter().any(|p| *p != 0));
    }

    #[test]
    fn bank_and_shop_draw_with_real_or_fallback_frames() {
        // without the cache the custom panels still draw (no panic, pixels)
        let mut s = state();
        s.bank_open = true;
        s.bank.push(InvItemView {
            slot: 0,
            item_id: 995,
            amount: 250,
            name: "Coins".into(),
        });
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.buf.iter().any(|p| *p != 0));
        // the bank rows are clickable in the same places as before (#43 e2e)
        let (bx, by, bw, _) = GameState::bank_rect(1024);
        let cmd = s.click_bank(1024.0, (bx + bw / 2) as f32, (by + 30) as f32, false);
        assert!(matches!(cmd, Some(Command::BankAction { slot: 0, .. })));
    }

    #[test]
    fn draw_produces_varied_pixels() {
        // F3 enables the translucent status band in the upper left.
        let mut s = state();
        s.show_debug = true;
        s.npcs.insert(
            7,
            NpcView {
                index: 7,
                npc_id: 1,
                x: 3223,
                y: 3218,
                plane: 0,
                hp_pct: 60,
                talkable: 0,
            },
        );
        s.push_chat("Welcome to 2009Scape!");
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        // world + HUD drawn: not one flat color
        assert!(screen.differs_from(screen.buf[0], 0.02));
        // HUD band at the top must be dark
        let hud_px = screen.buf[4 * 640 + 4];
        let (hr, _, _) = ((hud_px >> 16) & 0xFF, (hud_px >> 8) & 0xFF, hud_px & 0xFF);
        assert!(hr < 60, "hud should be dark, got r={hr}");
    }

    #[test]
    fn chat_history_caps_at_ten() {
        let mut s = state();
        for i in 0..15 {
            s.push_chat(&format!("line {i}"));
        }
        assert_eq!(s.chat.len(), 10);
        assert_eq!(s.chat.front().unwrap(), "line 5");
    }

    #[test]
    fn chat_hides_server_colour_tags() {
        let mut s = state();
        s.push_chat("Your King Black Dragon killcount is now: <col=ff0000>1</col>.");
        assert_eq!(
            s.chat.back().unwrap(),
            "Your King Black Dragon killcount is now: 1."
        );
        // a lone '<' is not a tag and stays
        assert_eq!(strip_colour_tags("a < b and <col=x"), "a < b and <col=x");
        assert_eq!(strip_colour_tags("plain"), "plain");
    }

    #[test]
    fn mode3d_center_click_walks_to_camera_target() {
        let mut s = state();
        s.mode3d = true;
        // camera hovers the player at its real ground height
        let ground = s.map.corner_height(s.player.x, s.player.y, s.player.plane);
        s.cam3.target = [s.player.x as f32 + 0.5, ground, s.player.y as f32 + 0.5];
        let cmd = s.click(800.0, 600.0, 400.0, 300.0, false).expect("walks");
        assert_eq!(
            cmd,
            Command::Walk {
                x: s.player.x,
                y: s.player.y,
                run: false
            }
        );
        assert_eq!(s.click_marker, Some((s.player.x, s.player.y)));
    }

    #[test]
    fn mode3d_click_on_npc_attacks_it() {
        let mut s = state();
        s.mode3d = true;
        let ground = s.map.corner_height(s.player.x, s.player.y, s.player.plane);
        s.cam3.target = [s.player.x as f32 + 0.5, ground, s.player.y as f32 + 0.5];
        s.handle_event(SessionEvent::NpcList(vec![NpcView {
            index: 7,
            npc_id: 1,
            x: s.player.x,
            y: s.player.y,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        }]));
        let cmd = s.click(800.0, 600.0, 400.0, 300.0, false).expect("attacks");
        assert_eq!(cmd, Command::AttackNpc(7));
    }

    #[test]
    fn mode3d_sky_click_is_ignored() {
        let mut s = state();
        s.mode3d = true;
        // degenerate pitch: even the top of the screen looks above the
        // horizon, so the picking ray never meets the ground plane
        s.cam3.pitch = 0.1;
        s.cam3.target = [s.player.x as f32 + 0.5, 0.0, s.player.y as f32 + 0.5];
        assert!(s.click(800.0, 600.0, 400.0, 10.0, false).is_none());
        assert!(s.click_marker.is_none());
    }

    #[test]
    fn same_redraw_running_steps_follow_the_actual_corner() {
        let mut game = state();
        game.run_enabled = true;
        game.handle_event(SessionEvent::Region {
            x: 3094,
            y: 3107,
            plane: 0,
        });
        game.handle_event(SessionEvent::PlayerPos {
            x: 3095,
            y: 3107,
            plane: 0,
        });
        game.handle_event(SessionEvent::PlayerPos {
            x: 3095,
            y: 3108,
            plane: 0,
        });
        let anim = &mut game.player_anim;
        assert!(anim.observe_position(3095, 3108, 0, 150.0));
        assert_eq!(anim.render_position(), (3094.5, 3107.0));
        assert_eq!(anim.movement_sequence(true), Some(821));
        anim.heading.advance(320.0);
        assert_eq!(anim.heading.yaw(), 1536);
        assert!(anim.observe_position(3095, 3108, 0, 300.0));
        assert_eq!(anim.render_position(), (3095.0, 3107.5));
        anim.heading.advance(320.0);
        assert_eq!(anim.heading.yaw(), 1024);
        assert_eq!(anim.movement_sequence(true), Some(824));
        assert!(!anim.observe_position(3095, 3108, 0, 150.0));
        assert_eq!(anim.render_position(), (3095.0, 3108.0));
        assert_eq!(anim.movement_sequence(false), Some(808));
    }

    #[test]
    #[ignore = "needs the real 530 cache packaged by the release workflow"]
    fn real_cache_native_player_turns_and_uses_original_locomotion_sequences() {
        let path = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let path = std::path::Path::new(&path);
        let cache = rs2009_protocol::cache::DiskCache::open(path).unwrap();
        // BAS 1: stationary turns (38–39), side/back strides (40–42),
        // running (6), and the idle/forward walk pair (1).
        assert_eq!(
            cache.group_file(2, 32, 1).unwrap().unwrap(),
            [
                38, 3, 55, 39, 3, 55, 40, 3, 52, 41, 3, 53, 42, 3, 54, 6, 3, 56, 1, 3, 40, 3, 51,
                0,
            ]
        );
        let mut game = GameState::new(Some(path), "Test".into(), "tester".into());
        game.handle_event(SessionEvent::Region {
            x: 3094,
            y: 3107,
            plane: 0,
        });
        game.run_enabled = true;
        game.handle_event(SessionEvent::PlayerPos {
            x: 3095,
            y: 3107,
            plane: 0,
        });
        game.frame_delta_ms = 20.0;
        let mut mesh = game.marker_mesh();
        assert!(
            mesh.verts.len() > 6,
            "the real animated player model reached the mesh"
        );
        assert_eq!(
            game.player_anim.heading.yaw(),
            2016,
            "first turn tick uses the shortest arc"
        );
        assert_eq!(
            game.player_anim.seq_id,
            Some(821),
            "counterclockwise stride while turning east"
        );
        for _ in 0..16 {
            game.build_markers(&mut mesh);
        }
        assert_eq!(game.player_anim.heading.yaw(), 1536);
        assert_eq!(game.player_anim.seq_id, Some(824), "run once aligned east");
    }

    /// Real-cache object/entity meshes for the Lumbridge spawn area (run
    /// with `RS2009_CACHE_DIR=... cargo test -- --ignored`).
    #[test]
    #[ignore]
    fn real_cache_objects_and_entities_mesh() {
        let dir = std::env::var("RS2009_CACHE_DIR")
            .unwrap_or_else(|_| "/home/z/my-project/realcache".to_string());
        if !std::path::Path::new(&dir).exists() {
            eprintln!("cache not present; skipping");
            return;
        }
        let mut game = GameState::new(
            Some(std::path::Path::new(&dir)),
            "test".into(),
            "player".into(),
        );
        // 1) static objects: walls + scenery around Lumbridge
        let objects = game.objects_mesh();
        assert!(
            objects.verts.len() > 50_000,
            "expected a dense Lumbridge object mesh, got {} verts",
            objects.verts.len()
        );
        // every triangle's indices are in range
        assert!(objects
            .idx
            .iter()
            .all(|i| (*i as usize) < objects.verts.len()));
        // 2) entity meshes: player + every spawned NPC id
        let markers = game.marker_mesh();
        assert!(markers.verts.len() > 1_000, "player model + diamonds");
        // 3) animated player vertices differ from the static pose
        // (walk animation applies)
        let walk = game.models.npc_mesh(1).expect("man composite");
        let skel_and_frame = game.player_anim.update(false, 0.0, &mut game.models);
        if let Some((skel_id, frame_idx)) = skel_and_frame {
            let skel = game.models.skeleton(skel_id).expect("walk skeleton");
            assert!(skel.frame(frame_idx).is_some(), "animation frame decodes");
        }
        let _ = walk;
    }

    #[test]
    fn mode3d_camera_follows_clamps() {
        // the camera orbit limits mirror the RS client
        let cam = crate::camera3::Camera3 {
            pitch: 2.5,
            dist: 500.0,
            ..crate::camera3::Camera3::default()
        };
        let c = cam.clamped();
        assert!((c.pitch - 1.5).abs() < 1e-5);
        assert_eq!(c.dist, 40.0);
    }

    #[test]
    fn summoning_offers_obelisk_pouch_scroll_and_follower_actions() {
        use rs2009_protocol::summoning::{FAMILIARS, OBELISK};
        assert_eq!(object_verb(OBELISK), "Infuse");
        assert_eq!(object_name(OBELISK), "Summoning obelisk");
        for kind in FAMILIARS {
            assert_eq!(item_action_for(kind.pouch), item_action::SUMMON);
            assert_eq!(item_action_label(kind.pouch), "Summon");
            assert_eq!(item_name(kind.pouch), kind.pouch_name);
            assert_eq!(item_action_for(kind.scroll), item_action::SUMMON);
            assert_eq!(item_action_label(kind.scroll), "Cast");
            assert_eq!(item_name(kind.scroll), kind.scroll_name);
            assert_eq!(npc_name(kind.npc), kind.name);
        }
    }

    #[test]
    fn hunter_actions_distinguish_traps_and_jars() {
        assert_eq!(item_action_label(10008), "Lay");
        assert_eq!(item_action_label(11256), "Release");
        assert_eq!(npc_name(6055), "Baby impling");
        assert_eq!(object_verb(19189), "Check");
        assert_eq!(object_name(19192), "Collapsed trap");
        assert_eq!(object_verb(19663), "Set-trap");
    }

    #[test]
    fn slayer_master_monsters_gem_and_passages_have_labels() {
        assert_eq!(npc_name(8273), "Turael");
        assert_eq!(npc_name(1615), "Abyssal demon");
        assert_eq!(npc_name(1624), "Dust devil");
        assert_eq!(item_action_for(4155), item_action::CHECK);
        assert_eq!(item_name(13263), "Slayer helmet");
        assert_eq!(object_verb(36002), "Climb-down");
        assert_eq!(object_verb(6439), "Climb-up");
    }

    #[test]
    fn item_actions_route_by_item_type() {
        assert_eq!(item_name(1505), "A magic scroll");
        assert_eq!(item_action_for(1505), item_action::READ);
        assert_eq!(item_action_label(1505), "Read");
        assert_eq!(item_action_for(315), item_action::EAT); // cooked shrimp
        assert_eq!(item_action_for(379), item_action::EAT); // lobster
        assert_eq!(item_action_for(526), item_action::BURY); // bones
        assert_eq!(item_action_for(1511), item_action::LIGHT); // logs
        assert_eq!(item_action_for(317), item_action::COOK); // raw shrimp
        assert_eq!(item_action_for(1277), item_action::EQUIP); // sword
        assert_eq!(item_action_for(33), item_action::EXTINGUISH); // lit candle
        assert_eq!(item_action_for(4539), item_action::EXTINGUISH); // lit oil lantern
        assert_eq!(item_action_label(4550), "Extinguish"); // bullseye lantern
        assert_eq!(item_action_for(36), item_action::EQUIP); // unlit candle
        assert_eq!(item_action_for(3839), item_action::CHECK); // damaged book
        assert_eq!(item_action_label(3841), "Check");
        assert_eq!(item_action_for(3840), item_action::PREACH); // holy book
        assert_eq!(item_action_label(3844), "Preach");
        // every upstream lamp (#112) rubs instead of equipping
        for lamp in [
            2528, 4447, 12627, 12628, 13227, 11137, 11139, 11141, 11753, 11754, 11755, 11185,
            11186, 11187, 14574, 14575, 14576, 14580, 14581, 14582, 14633, 14634, 14635,
        ] {
            assert_eq!(item_action_for(lamp), item_action::RUB, "lamp {lamp}");
            assert_eq!(item_action_label(lamp), "Rub", "lamp {lamp}");
        }
    }

    #[test]
    fn enchanted_jewellery_keeps_wear_and_adds_rub() {
        // every upstream jewellery id (#107) keeps the Wear left-click and
        // gains a Rub option in the right-click menu
        for j in [
            2552, 2554, 2556, 2558, 2560, 2562, 2564, 2566, 1712, 1710, 1708, 1706, 1704, 10354,
            10356, 10358, 10360, 10362, 3853, 3855, 3857, 3859, 3861, 3863, 3865, 3867, 11194,
            11193, 11192, 11191, 11190, 11118, 11120, 11122, 11124, 11126, 11105, 11107, 11109,
            11111, 11113, 13281, 13282, 13283, 13284, 13285, 13286, 13287, 13288, 2570,
        ] {
            assert!(is_enchanted_jewellery(j), "jewellery {j}");
            assert_eq!(
                item_action_for(j),
                item_action::EQUIP,
                "jewellery {j} wears"
            );
            assert_eq!(
                item_secondary_action(j),
                Some((item_action::RUB, "Rub")),
                "jewellery {j} rubs"
            );
        }
        // a plain sword has no secondary action
        assert_eq!(item_secondary_action(1277), None);
        assert!(!is_enchanted_jewellery(1277));
    }

    #[test]
    fn bank_panel_clicks_withdraw() {
        let mut s = state();
        let w = 640.0;
        s.bank_open = true;
        s.bank = vec![InvItemView {
            slot: 0,
            item_id: 995,
            amount: 500,
            name: "Coins".into(),
        }];
        let (bx, by, _, _) = GameState::bank_rect(640);
        let sx = (bx + 30) as f32;
        let sy = (by + 26 + 11) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, sx, sy, false),
            Some(Command::BankAction {
                slot: 0,
                action: bank_action::WITHDRAW_ONE
            })
        );
        // right-click takes the whole stack
        assert_eq!(
            s.click_panel(w, 480.0, sx, sy, true),
            Some(Command::BankAction {
                slot: 0,
                action: bank_action::WITHDRAW_ALL
            })
        );
        // with the bank open, pack clicks deposit
        let layout = PackLayout::new(640, 480);
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 995,
            amount: 100,
            name: "Coins".into(),
        }];
        let ix = (layout.cells_x() + PackLayout::CELL_W / 2) as f32;
        let iy = (layout.inventory_y() + layout.cell_h / 2) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, ix, iy, false),
            Some(Command::BankAction {
                slot: 0,
                action: bank_action::DEPOSIT_ALL
            })
        );
    }

    #[test]
    fn dialogue_box_options_and_continue() {
        let mut s = state();
        let w = 640.0;
        s.dialogue = Some(DialogueView {
            npc_index: 1,
            name: "Cook".into(),
            line: "What's wrong?".into(),
            options: vec!["I'll help.".into(), "Too busy.".into()],
        });
        let (dx, dy, _, _) = GameState::dialogue_rect(640, 480);
        // click option 1 (first row under the speech text)
        let sx = (dx + 20) as f32;
        let sy = (dy + 54 + 8) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, sx, sy, false),
            Some(Command::DialogueChoice(0))
        );
        let sy2 = (dy + 54 + 16 + 8) as f32;
        assert_eq!(
            s.click_panel(w, 480.0, sx, sy2, false),
            Some(Command::DialogueChoice(1))
        );
        // optionless dialogue: any click closes and reports continue
        s.dialogue = Some(DialogueView::npc(1, "Cook", "Thanks!"));
        assert_eq!(
            s.click_panel(w, 480.0, (dx + 20) as f32, (dy + 40) as f32, false),
            Some(Command::DialogueChoice(0))
        );
        assert!(s.dialogue.is_none());
    }

    #[test]
    fn six_option_menu_grows_and_clicks_every_row() {
        let mut s = state();
        // the lamp skill picker sends six rows (#112)
        s.dialogue = Some(DialogueView {
            npc_index: 0,
            name: "Lamp".into(),
            line: "Which skill?".into(),
            options: (0..6).map(|i| format!("skill {i}")).collect(),
        });
        let (dx, dy, _, h) = GameState::dialogue_rect_rows(640, 480, 6);
        assert_eq!(h, 130 + 4 * 16, "the box grows for the extra rows");
        for row in 0..6u8 {
            let sy = (dy + 54 + row as i32 * 16 + 8) as f32;
            assert_eq!(
                s.click_panel(640.0, 480.0, (dx + 20) as f32, sy, false),
                Some(Command::DialogueChoice(row)),
                "row {row}"
            );
        }
    }

    #[test]
    fn talkable_npc_click_talks_instead_of_attacking() {
        let mut s = state();
        s.npcs.insert(
            5,
            NpcView {
                index: 5,
                npc_id: 278,
                x: 3209,
                y: 3217,
                plane: 0,
                hp_pct: 100,
                talkable: 1,
            },
        );
        let (nx, ny) = s.camera.world_to_screen(640.0, 480.0, 3209, 3217);
        let cmd = s.click(640.0, 480.0, nx, ny, false).unwrap();
        assert_eq!(cmd, Command::NpcTalk(5));
    }

    #[test]
    fn minimap_click_maps_to_world_tiles() {
        let s = state();
        // the centre of the minimap is the player position
        let (mx, my) = GameState::minimap_origin(640);
        let cx = (mx + MINIMAP_SIZE / 2) as f32;
        let cy = (my + MINIMAP_SIZE / 2) as f32;
        assert_eq!(s.minimap_click(640, cx, cy), Some((s.player.x, s.player.y)));
        // a click 3 tiles east (+12 px)
        assert_eq!(
            s.minimap_click(640, cx + 12.0, cy),
            Some((s.player.x + 3, s.player.y))
        );
        // outside the map: nothing
        assert_eq!(s.minimap_click(640, 10.0, 10.0), None);
    }

    #[test]
    #[ignore = "needs the real 530 cache packaged by the release workflow"]
    fn real_cache_native_tutorial_room_has_textured_walls_and_rug() {
        let cache = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let mut game = GameState::new(
            Some(std::path::Path::new(&cache)),
            "Test".into(),
            "tester".into(),
        );
        game.player.x = 3094;
        game.player.y = 3107;
        game.player.plane = 0;
        let ground = game.map.corner_height(3094, 3107, 0);
        let room = game.objects_mesh();
        // Window wall loc 33525 is flush with the west edge of (3098,3106).
        assert!(
            room.verts.iter().any(|v| {
                let [x, y, z] = v.pos;
                v.material == 83 + 1
                    && (x - 3098.0).abs() < 0.01
                    && (3106.0..=3107.0).contains(&z)
                    && y > ground + 1.5
            }),
            "the room's window wall should have its plaster texture at the tile edge"
        );
        // The inner carpet and its border use different projections.
        for material in [106, 475, 478] {
            assert!(
                room.verts.iter().any(|v| {
                    let [x, y, z] = v.pos;
                    v.material == material + 1
                        && (3091.0..3098.0).contains(&x)
                        && (3104.0..3110.0).contains(&z)
                        && (y - ground - 3.0 / 128.0).abs() < 0.001
                }),
                "missing carpet material {material}"
            );
        }
        assert!(
            room.verts.iter().any(|v| {
                let [x, _, z] = v.pos;
                v.material == 107
                    && (3092.0..3097.0).contains(&x)
                    && (3105.0..3109.0).contains(&z)
                    && v.color[2] > v.color[0] + 0.08
            }),
            "the grayscale carpet texture must retain its authored blue face tint"
        );
        assert!(
            room.verts.iter().any(|v| {
                let [x, y, z] = v.pos;
                v.material == 111 + 1
                    && (3095.0..3096.0).contains(&x)
                    && (3111.0..3113.0).contains(&z)
                    && y > ground + 0.5
            }),
            "the bookcase should keep its original projected wood texture"
        );
    }

    #[test]
    #[ignore = "needs the original 530 cache packaged by the release workflow"]
    fn real_cache_native_hud_draws_the_compass_orbs_and_correct_tab_icons() {
        let cache = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let mut game = GameState::new(
            Some(std::path::Path::new(&cache)),
            "Test".into(),
            "tester".into(),
        );
        let mut screen = Screen::new(765, 503);
        let mut font = Font::embedded();
        let [tab_x, tab_y, _, _] = GameState::tab_strip_rect(765, 503);
        let pixel =
            |screen: &Screen, x: i32, y: i32| screen.buf[y as usize * screen.width + x as usize];
        let settings_x = tab_x + 11 * GameState::TAB_W + 16;
        game.tutorial_step = Some(0);
        game.draw_tabs(&mut screen, &mut font);
        let locked_pixel = pixel(&screen, settings_x, tab_y + 18);
        assert_eq!(
            game.tab_hit(765, 503, settings_x as f32, (tab_y + 18) as f32),
            None
        );
        game.tutorial_step = Some(1);
        game.draw_tabs(&mut screen, &mut font);
        assert_eq!(
            game.tab_hit(765, 503, settings_x as f32, (tab_y + 18) as f32),
            Some("Settings")
        );
        assert_ne!(locked_pixel, 0xff1c1c1c);
        assert_eq!(
            pixel(&screen, settings_x, tab_y + 18),
            0xff1c1c1c,
            "the original wrench, not the inventory icon"
        );

        game.draw_minimap(&mut screen, &mut font);
        assert_eq!(
            pixel(&screen, 617, 21),
            0xfff6f5f1,
            "compass needle over the compass stencil"
        );
        let [x, y, _, _] = Orb::Health.bounds(765);
        assert_eq!(pixel(&screen, x + 17, y + 17), 0xffc02c02);
        let [x, y, _, _] = Orb::Prayer.bounds(765);
        assert_eq!(pixel(&screen, x + 17, y + 17), 0xffcbe4cf);
        let [x, y, _, _] = game.orb_rect(Orb::Run, 765);
        let walking = pixel(&screen, x + 21, y + 19);
        game.run_enabled = true;
        game.draw_minimap(&mut screen, &mut font);
        assert_ne!(
            pixel(&screen, x + 21, y + 19),
            walking,
            "run toggle changes the orb art"
        );
    }

    #[test]
    fn condition_cure_items_are_eaten_and_potions_are_drunk() {
        // antipoison / antidote / relicym potions use the Drink verb (#75)
        assert_eq!(item_action_for(175), item_action::EAT);
        assert_eq!(item_action_label(175), "Drink");
        assert_eq!(item_action_for(2448), item_action::EAT);
        assert_eq!(item_action_label(2448), "Drink");
        assert_eq!(item_action_label(4842), "Drink");
        assert_eq!(item_action_label(5952), "Drink");
        // strange fruit and poison karambwan are eaten
        assert_eq!(item_action_for(464), item_action::EAT);
        assert_eq!(item_action_label(464), "Eat");
        assert_eq!(item_action_for(3146), item_action::EAT);
        assert_eq!(item_action_label(3146), "Eat");
        // ordinary items still equip
        assert_eq!(item_action_for(1205), item_action::EQUIP);
    }
}

#[cfg(test)]
mod nature_spirit_controls {
    use super::*;
    #[test]
    fn nature_spirit_inventory_actions_expose_original_quest_operations() {
        for (id, label) in [
            (2957, "Fill"),
            (2958, "Fill"),
            (2963, "Cast bloom"),
            (2968, "Cast bloom"),
            (2967, "Read"),
        ] {
            assert_eq!(item_action_for(id), item_action::CHECK);
            assert_eq!(item_action_label(id), label);
        }
        assert_eq!(
            item_secondary_action(2963),
            Some((item_action::EQUIP, "Wield"))
        );
    }
}
