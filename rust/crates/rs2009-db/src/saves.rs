//! Player save storage — the JSON blobs in `members.bank`, `.inventory`,
//! `.equipment` plus skill XP mirrored into `highscores.xp_0..xp_23`.

use super::{accounts::IronManMode, Db, DbError};
use serde::{Deserialize, Serialize};

/// Permanent achievement ids, independent of inventory and lamp consumption.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diaries {
    pub tasks: std::collections::BTreeSet<u8>,
    pub claimed: std::collections::BTreeSet<u8>,
}

/// One inventory/bank slot: item id + amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub id: u16,
    pub amount: u32,
}

/// Independent pinned Barbarian Training attributes (0 unstarted, 1 learning,
/// 2 demonstrated, 3 reported to Otto). The old bundled quest cannot prove them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarbarianTraining {
    pub source_stages: bool,
    pub stages: [u8; 7],
    pub spear_rejected: bool,
    pub prayer_bonus: u32,
    pub whirlpool_warned: bool,
}

/// Independent main-quest submissions and personal boiler, paused while offline.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RagAndBoneMan {
    pub source_stages: bool,
    pub submitted: u8,
    pub logs: bool,
    pub pot: Option<u8>,
    pub remaining: u8,
    pub ready: bool,
}

/// Original Tribal Totem progression. Absence identifies the condensed legacy route.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TribalTotem {
    pub source_stages: bool,
    pub book_read: bool,
    pub door_unlocked: bool,
    pub stairs_checked: bool,
    pub chest_open: bool,
}

/// Appearance selection for the model (ids into the client style tables).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub hair: i32,
    pub torso: i32,
    pub arms: i32,
    pub legs: i32,
    pub boots: i32,
    pub gender: u8,
    #[serde(default)]
    pub kit_indices: Option<[u8; 7]>,
    #[serde(default)]
    pub body_colors: [u8; 5],
    #[serde(default)]
    pub one_button_mouse: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            hair: 0,
            torso: 18,
            arms: 26,
            legs: 36,
            boots: 42,
            gender: 0,
            kit_indices: None,
            body_colors: [0; 5],
            one_button_mouse: false,
        }
    }
}

/// Position in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: u16,
    pub y: u16,
    pub plane: u8,
}

/// Contacts and ranks use the same ASCII case folding as account lookups.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Social {
    pub friends: std::collections::BTreeSet<String>,
    pub ignored: std::collections::BTreeSet<String>,
    pub privacy: u8,
    pub split: bool,
    pub channel: Option<String>,
    pub owned: Option<Clan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clan {
    pub title: String,
    pub talk: u8,
    pub kick: u8,
    pub ranks: std::collections::BTreeMap<String, u8>,
}

/// Read the owner's saved channel when its first member joins while the owner is offline.
pub fn offline_social(db: &Db, owner: &str) -> Result<Option<Social>, DbError> {
    let uid: Option<i64> = db.with_conn(|conn| {
        Ok(conn
            .query_row(
                "SELECT UID FROM members WHERE username = ?1",
                [owner],
                |row| row.get(0),
            )
            .optional()?)
    })?;
    match uid {
        Some(id) => Ok(load_save(db, id)?.map(|save| save.social)),
        None => Ok(None),
    }
}

fn full_special_energy() -> u8 {
    100
}

/// One active assignment, keyed by the representative NPC id of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlayerTask {
    pub master: u16,
    pub family: u16,
    pub remaining: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slayer {
    pub task: Option<SlayerTask>,
    pub completed: u32,
    pub streak: u32,
    pub points: u32,
    pub helmet_unlocked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankSettings {
    pub tabs: [String; 9],
    pub assigned: std::collections::BTreeMap<u16, u8>,
    pub insert: bool,
    pub placeholders: bool,
    pub noted: bool,
    pub pin_hash: Option<String>,
    pub delete_after: Option<u64>,
    pub retry_after: u64,
}
impl BankSettings {
    pub fn matches_pin(&self, pin: &str) -> bool {
        self.pin_hash
            .as_ref()
            .is_some_and(|hash| bcrypt::verify(pin, hash).unwrap_or(false))
    }
}

/// Pets age only while following. Familiar cargo remains claimable after a disconnect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pet {
    pub age: u32,
    pub hunger: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summoning {
    pub cat: Option<Pet>,
    pub dog: Option<Pet>,
    pub cargo: Vec<ItemStack>,
    /// Fractional experience left over after the world rate is applied.
    pub tenths: u8,
}

/// Scroll items encode the route and step. Auxiliary progress belongs to the player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trails {
    pub catalog_version: u8,
    pub defeated_clue: Option<u16>,
    pub encounter_clue: Option<u16>,
    pub second_emote: Option<u16>,
    pub read: Option<u16>,
    pub puzzle: Option<[u8; 9]>,
    pub wizard_defeated: bool,
    pub completed: [u32; 3],
    pub skill_ticks_left: u16,
    pub encounter: Option<Encounter>,
}

/// The world allocates a fresh NPC index each session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Encounter {
    pub npc: u16,
    pub position: Position,
    pub hp: i16,
    pub ticks: u16,
    pub choice: u8,
}

/// A saved deposit is refundable on restart. An atomic settlement transfers
/// the losing player's deposit to the winner.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Competition {
    pub commendations: u32,
    pub honour: [u32; 4],
    pub clan_wins: u32,
    pub duels: u32,
    pub bounties: u32,
    pub purse: u32,
    pub tickets: u32,
    pub tokens: u32,
}

/// Per-character arena unlocks and unspent training currency.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arenas {
    /// One bit per brother, in crypt order.
    pub crypts: u8,
    pub kolodion: bool,
    /// One bit per pair of cape and staff already claimed.
    pub gods: u8,
    /// Telekinetic, alchemist, graveyard and enchantment.
    pub pizazz: [u32; 4],
}

/// Personal activity progress. Week and day are UTC buckets, independent of server restarts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activities {
    #[serde(default)]
    pub bert_next: u64,
    #[serde(default)]
    pub vine_points: u32,
    pub champions: u16,
    pub cape_claimed: bool,
    pub penguin_week: u64,
    pub penguins: u16,
    pub points: u8,
    pub job: Option<u8>,
    pub stamps: u16,
    pub barcrawl: bool,
    pub star_claim: Option<u64>,
    pub holiday_year: [u16; 3],
}

/// The serializable player save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSave {
    #[serde(default)]
    pub social: Social,
    /// The single planted spirit tree (patch id, maturity in Unix seconds).
    #[serde(default)]
    pub spirit_tree: Option<(u16, u64)>,
    #[serde(default)]
    pub farm: crate::farming::Farm,
    pub position: Position,
    pub appearance: Appearance,
    /// None for existing saves and after leaving Tutorial Island.
    #[serde(default)]
    pub tutorial_step: Option<u8>,
    /// 24 skill levels (rev 530, index = skill id).
    pub levels: [u8; 24],
    /// 24 skill XP values.
    pub xp: [i32; 24],
    pub inventory: Vec<ItemStack>,
    pub equipment: Vec<ItemStack>,
    pub bank: Vec<ItemStack>,
    #[serde(default)]
    pub bank_settings: BankSettings,
    /// Music, effects, brightness and the display/input flags.
    #[serde(default)]
    pub client_options: Option<[u8; 4]>,
    /// Run energy 0..100.
    pub run_energy: u8,
    #[serde(default = "full_special_energy")]
    pub special_energy: u8,
    #[serde(default)]
    pub spellbook: u8,
    /// Quest stages: (quest id, stage; 0 = not started, 100 = complete).
    #[serde(default)]
    pub quests: Vec<(u8, u8)>,
    /// Quest points earned.
    #[serde(default)]
    pub quest_points: u16,
    /// None identifies saves predating the scroll unlock. New saves persist false.
    #[serde(default)]
    pub ardougne_teleport: Option<bool>,
    #[serde(default)]
    pub tears_at: u64,
    #[serde(default)]
    pub tears_of_guthix: TearsOfGuthix,
    #[serde(default)]
    pub death_plateau: DeathPlateau,
    #[serde(default)]
    pub witch_house: WitchHouse,
    #[serde(default)]
    pub gertrude: GertrudeCat,
    #[serde(default)]
    pub lost_city: LostCity,
    #[serde(default)]
    pub priest_in_peril: PriestInPeril,
    #[serde(default)]
    pub family_crest: FamilyCrest,
    #[serde(default)]
    pub golem: Golem,
    #[serde(default)]
    pub digsite: Digsite,
    #[serde(default)]
    pub tribal_totem: TribalTotem,
    #[serde(default)]
    pub rag_and_bone_man: RagAndBoneMan,
    #[serde(default)]
    pub barbarian_training: BarbarianTraining,
    #[serde(default)]
    pub nature_spirit: NatureSpiritState,
    #[serde(default)]
    pub jungle_potion: JunglePotion,
    #[serde(default)]
    pub curse_of_zaros: CurseOfZaros,
    #[serde(default)]
    pub recruitment_drive: RecruitmentDrive,
    #[serde(default)]
    pub troll_stronghold: TrollStronghold,
    #[serde(default)]
    pub heroes: Heroes,
    #[serde(default)]
    pub unlocked_music: std::collections::BTreeSet<u16>,
    #[serde(default)]
    pub diaries: Diaries,
    #[serde(default)]
    pub slayer: Slayer,
    /// Reusable gear from active Hunter traps, returned when reconnecting.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hunter_gear: Vec<u16>,
    #[serde(default)]
    pub trails: Trails,
    #[serde(default)]
    pub arenas: Arenas,
    #[serde(default)]
    pub competition: Competition,
    #[serde(default)]
    pub activities: Activities,
    #[serde(default)]
    pub summoning: Summoning,
    #[serde(default)]
    pub house: Option<crate::construction::House>,
    /// Boss kill counters (#111): (boss family ordinal, kills). Entries with
    /// zero kills are not stored; older saves default to an empty list.
    #[serde(default)]
    pub boss_kills: Vec<(u8, u32)>,
    /// God book progress (#108): index of the damaged book whose pages
    /// are being collected (`0..3`, or `255` for none) and the page bitmask.
    #[serde(default = "no_god_book")]
    pub god_book: u8,
    #[serde(default)]
    pub god_pages: u8,
    /// Completed Agility course laps (#66). Older saves default to 0.
    #[serde(default)]
    pub agility_laps: u32,
    /// Poison severity (#75): 0 = not poisoned. Older saves default to 0.
    #[serde(default)]
    pub poison_severity: u16,
    /// Ticks until the next poison hit (#75).
    #[serde(default)]
    pub poison_ticks: u16,
    /// Remaining disease hits (#75): 0 = healthy.
    #[serde(default)]
    pub disease_hits: u8,
    /// Ticks until the next disease hit (#75).
    #[serde(default)]
    pub disease_ticks: u16,
    /// Remaining poison immunity ticks (#75).
    #[serde(default)]
    pub poison_immunity_ticks: u32,
    /// Remaining movement-lock ticks from bind/snare/entangle (#75).
    #[serde(default)]
    pub freeze_ticks: u16,
    /// Remaining teleblock ticks (#75).
    #[serde(default)]
    pub teleblock_ticks: u16,
}

/// Durable Recruitment Drive unlocks; the five-room attempt resets on logout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecruitmentDrive {
    pub source_stages: bool,
    pub original_gender: Option<u8>,
    pub gaze_of_saradomin: bool,
    pub falador_respawn: bool,
}

/// Original Heroes' Quest side conditions, independent of feather/eel inventory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heroes {
    pub source_stages: bool,
    pub rock_mined: bool,
    pub phoenix_brief: bool,
    pub black_arm_brief: bool,
    pub grubor: bool,
    pub alfonse: bool,
    pub charlie: bool,
    pub garv: bool,
    pub mansion: bool,
    pub grip_papers: bool,
    pub cupboard: bool,
    pub kitchen_wall: bool,
    pub side_door: bool,
    pub grip_defeated: bool,
    pub treasure_door: bool,
}

/// Original Gertrude stages and the repeatable crate-search clue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GertrudeCat {
    pub source_stages: bool,
    /// Hearing the kittens enables the next successful crate search.
    pub kitten_heard: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
/// Distinguishes original Lost City stages from the former condensed route.
pub struct LostCity {
    pub source_stages: bool,
}

/// Original Priest in Peril stages, monument substitutions and essence batches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PriestInPeril {
    pub source_stages: bool,
    pub key_taken: bool,
    /// One bit for each optional golden monument gift (3493 through 3498).
    pub monuments: u8,
    pub essence_remaining: u8,
}
impl Default for PriestInPeril {
    fn default() -> Self {
        Self {
            source_stages: false,
            key_taken: false,
            monuments: 0,
            essence_remaining: 50,
        }
    }
}

/// Original quest progress and snapshots taken after a completed Tears session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TearsOfGuthix {
    pub source_stages: bool,
    pub rope_attached: bool,
    pub oil_ready: bool,
    pub last_played: Option<u64>,
    pub previous_xp: u64,
    pub previous_qp: u16,
}

/// Marks saves using the original Jungle Potion stages (0..11/100).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JunglePotion {
    pub source_stages: bool,
}

/// Original Family Crest stages and the remembered gauntlet conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FamilyCrest {
    pub source_stages: bool,
    pub gauntlets: u16,
}
impl Default for FamilyCrest {
    fn default() -> Self {
        Self {
            source_stages: false,
            gauntlets: 778,
        }
    }
}

/// Source quest stage stays 10 while its independent security/combat flags advance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WitchHouse {
    pub source_stages: bool,
    pub diary_read: bool,
    pub house: bool,
    pub cellar: bool,
    pub garden: bool,
    pub shed: bool,
    pub magnet_attached: bool,
    /// Next experiment form, 0..4; four means all defeated.
    pub form: u8,
}

/// Original Troll Stronghold stage marker and recoverable, privately earned loot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrollStronghold {
    pub source_stages: bool,
    /// Bits 0/1/2 certify an unclaimed prison/Twig/Berry key after a full pack.
    pub keys_due: u8,
    pub dad_surrender: bool,
    pub ruthless: bool,
}

/// Persistent private puzzle placements and Harold's finite wager bankroll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeathPlateau {
    pub source_stages: bool,
    pub harold_money: u32,
    pub balls: [u16; 6],
}
impl Default for DeathPlateau {
    fn default() -> Self {
        Self {
            source_stages: false,
            harold_money: 200,
            balls: [0; 6],
        }
    }
}

/// Serde default for [`PlayerSave::god_book`] (no book in progress).
pub fn no_god_book() -> u8 {
    255
}

impl Default for PlayerSave {
    fn default() -> Self {
        let mut levels = [1u8; 24];
        levels[3] = 10; // Hitpoints starts at 10
        let mut xp = [0i32; 24];
        xp[3] = 1154; // Hitpoints xp for level 10
        Self {
            social: Social::default(),
            spirit_tree: None,
            farm: Default::default(),
            position: Position {
                x: 3222,
                y: 3218,
                plane: 0,
            }, // Lumbridge home
            appearance: Appearance::default(),
            tutorial_step: None,
            levels,
            xp,
            inventory: vec![
                ItemStack {
                    id: 1351,
                    amount: 1,
                }, // bronze axe
                ItemStack {
                    id: 1265,
                    amount: 1,
                }, // bronze pickaxe
                ItemStack { id: 590, amount: 1 }, // tinderbox
                ItemStack { id: 303, amount: 1 }, // small fishing net
                ItemStack {
                    id: 1205,
                    amount: 1,
                }, // bronze dagger
                ItemStack {
                    id: 1277,
                    amount: 1,
                }, // bronze sword
                ItemStack {
                    id: 1171,
                    amount: 1,
                }, // wooden shield
                ItemStack { id: 841, amount: 1 }, // shortbow
                ItemStack {
                    id: 882,
                    amount: 25,
                }, // bronze arrows
                ItemStack {
                    id: 556,
                    amount: 25,
                }, // air rune
                ItemStack {
                    id: 558,
                    amount: 15,
                }, // mind rune
                ItemStack {
                    id: 562,
                    amount: 15,
                }, // chaos rune? (starter kit approximation)
                ItemStack {
                    id: 995,
                    amount: 25,
                }, // coins
            ],
            equipment: vec![],
            bank: vec![],
            bank_settings: BankSettings::default(),
            client_options: None,
            run_energy: 100,
            special_energy: full_special_energy(),
            spellbook: 0,
            quests: Vec::new(),
            quest_points: 0,
            ardougne_teleport: Some(false),
            tears_at: 0,
            tears_of_guthix: TearsOfGuthix::default(),
            death_plateau: DeathPlateau::default(),
            witch_house: WitchHouse::default(),
            gertrude: GertrudeCat::default(),
            lost_city: LostCity::default(),
            priest_in_peril: PriestInPeril::default(),
            family_crest: FamilyCrest::default(),
            golem: Golem::default(),
            digsite: Digsite::default(),
            tribal_totem: TribalTotem::default(),
            rag_and_bone_man: RagAndBoneMan::default(),
            barbarian_training: BarbarianTraining::default(),
            nature_spirit: NatureSpiritState::default(),

            jungle_potion: JunglePotion::default(),
            curse_of_zaros: CurseOfZaros::default(),
            recruitment_drive: RecruitmentDrive::default(),
            troll_stronghold: TrollStronghold::default(),
            heroes: Heroes::default(),
            unlocked_music: Default::default(),
            diaries: Diaries::default(),
            slayer: Slayer::default(),
            hunter_gear: Vec::new(),
            trails: Trails::default(),
            arenas: Arenas::default(),
            competition: Competition::default(),
            activities: Activities::default(),
            summoning: Summoning::default(),
            house: None,
            boss_kills: Vec::new(),
            god_book: no_god_book(),
            god_pages: 0,
            agility_laps: 0,
            poison_severity: 0,
            poison_ticks: 0,
            disease_hits: 0,
            disease_ticks: 0,
            poison_immunity_ticks: 0,
            freeze_ticks: 0,
            teleblock_ticks: 0,
        }
    }
}

/// Commit both sides of a wager together. Payouts affect inventories and
/// competition records only. Normal saves continue to mirror skill totals.
pub fn settle_match(db: &Db, pair: [(i64, PlayerSave); 2]) -> Result<(), DbError> {
    db.with_conn(|conn| {
        let tx = conn.unchecked_transaction()?;
        for (uid, save) in pair {
            let json = serde_json::to_string(&save)?;
            if tx.execute(
                "UPDATE members SET bank = ?1 WHERE UID = ?2",
                rusqlite::params![json, uid],
            )? != 1
            {
                return Err(rusqlite::Error::QueryReturnedNoRows.into());
            }
        }
        tx.commit()?;
        Ok(())
    })
}

/// Loads a player's save, if any was stored.
pub fn load_save(db: &Db, uid: i64) -> Result<Option<PlayerSave>, DbError> {
    let row: Option<Option<String>> = db.with_conn(|conn| {
        conn.query_row("SELECT bank FROM members WHERE UID = ?1", [uid], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()
        .map_err(Into::into)
    })?;
    match row {
        None => Ok(None),
        Some(json_opt) => match json_opt {
            Some(json) if !json.is_empty() => Ok(Some(serde_json::from_str(&json)?)),
            _ => Ok(None),
        },
    }
}

/// Stores (or replaces) a player's save and mirrors XP into `highscores`.
pub fn store_save(db: &Db, uid: i64, save: &PlayerSave) -> Result<(), DbError> {
    let json = serde_json::to_string(save)?;
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE members SET bank = ?1 WHERE UID = ?2",
            rusqlite::params![json, uid],
        )?;
        let total_xp: i64 = save.xp.iter().map(|&x| x as i64).sum();
        let total_level: i64 = save.levels.iter().map(|&l| l as i64).sum();
        conn.execute(
            "UPDATE highscores SET total_level = ?1, total_xp = ?2,
             xp_0=?3, xp_1=?4, xp_2=?5, xp_3=?6, xp_4=?7, xp_5=?8, xp_6=?9, xp_7=?10,
             xp_8=?11, xp_9=?12, xp_10=?13, xp_11=?14, xp_12=?15, xp_13=?16, xp_14=?17,
             xp_15=?18, xp_16=?19, xp_17=?20, xp_18=?21, xp_19=?22, xp_20=?23, xp_21=?24,
             xp_22=?25, xp_23=?26
             WHERE UID = ?27",
            rusqlite::params![
                total_level,
                total_xp,
                save.xp[0],
                save.xp[1],
                save.xp[2],
                save.xp[3],
                save.xp[4],
                save.xp[5],
                save.xp[6],
                save.xp[7],
                save.xp[8],
                save.xp[9],
                save.xp[10],
                save.xp[11],
                save.xp[12],
                save.xp[13],
                save.xp[14],
                save.xp[15],
                save.xp[16],
                save.xp[17],
                save.xp[18],
                save.xp[19],
                save.xp[20],
                save.xp[21],
                save.xp[22],
                save.xp[23],
                uid
            ],
        )?;
        Ok(())
    })
}

/// Reads the stored ironman mode for an account.
pub fn ironman_mode(db: &Db, uid: i64) -> Result<IronManMode, DbError> {
    let v: i64 = db.with_conn(|conn| {
        Ok(conn.query_row(
            "SELECT ironManMode FROM members WHERE UID = ?1",
            [uid],
            |r| r.get(0),
        )?)
    })?;
    Ok(match v {
        1 => IronManMode::IronMan,
        2 => IronManMode::UltimateIronMan,
        3 => IronManMode::HardcoreIronMan,
        _ => IronManMode::None,
    })
}

// rusqlite OptionalExtension
use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{accounts::create_account, accounts::Rights, Db};

    #[test]
    fn competition_failure_rolls_back_both_sides_and_legacy_saves_have_no_stake() {
        let db = Db::open_in_memory().unwrap();
        let a = create_account(&db, "amber", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        store_save(&db, a.uid, &save).unwrap();
        save.competition.purse = 100;
        assert!(settle_match(&db, [(a.uid, save.clone()), (-1, save.clone())]).is_err());
        assert_eq!(load_save(&db, a.uid).unwrap(), Some(PlayerSave::default()));

        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("competition");
        old.as_object_mut().unwrap().remove("arenas");
        let recovered: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(recovered.competition, Competition::default());
        assert_eq!(recovered.arenas, Arenas::default());
    }

    #[test]
    fn save_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "saver", "pw", Rights::Player, IronManMode::None).unwrap();
        assert!(load_save(&db, account.uid).unwrap().is_none());

        let mut save = PlayerSave::default();
        save.position = Position {
            x: 3200,
            y: 3200,
            plane: 1,
        };
        save.inventory.push(ItemStack {
            id: 995,
            amount: 1000,
        });
        save.levels[2] = 50;
        save.xp[2] = 101_333;
        store_save(&db, account.uid, &save).unwrap();

        let loaded = load_save(&db, account.uid).unwrap().unwrap();
        assert_eq!(loaded, save);
    }

    #[test]
    fn boss_kills_persist_and_old_saves_still_load() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "bosser", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        save.boss_kills = vec![(0, 12), (14, 3)];
        store_save(&db, account.uid, &save).unwrap();
        let loaded = load_save(&db, account.uid).unwrap().unwrap();
        assert_eq!(loaded.boss_kills, vec![(0, 12), (14, 3)]);

        // a save written before #111 has no boss_kills field at all
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("boss_kills");
        let parsed: PlayerSave = serde_json::from_value(old).unwrap();
        assert!(parsed.boss_kills.is_empty());
    }

    #[test]
    fn god_book_progress_persists_and_old_saves_default_to_none() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "booker", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        assert_eq!(save.god_book, no_god_book());
        save.god_book = 1;
        save.god_pages = 0b1010;
        store_save(&db, account.uid, &save).unwrap();
        let loaded = load_save(&db, account.uid).unwrap().unwrap();
        assert_eq!(loaded.god_book, 1);
        assert_eq!(loaded.god_pages, 0b1010);

        // saves written before #108 have neither field
        let mut old = serde_json::to_value(&save).unwrap();
        let obj = old.as_object_mut().unwrap();
        obj.remove("god_book");
        obj.remove("god_pages");
        let parsed: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(parsed.god_book, 255);
        assert_eq!(parsed.god_pages, 0);
    }

    #[test]
    fn agility_laps_persist_and_old_saves_default_to_zero() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "runner", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        assert_eq!(save.agility_laps, 0);
        save.agility_laps = 7;
        store_save(&db, account.uid, &save).unwrap();
        let loaded = load_save(&db, account.uid).unwrap().unwrap();
        assert_eq!(loaded.agility_laps, 7);

        // saves written before #66 have no agility_laps field
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("agility_laps");
        let parsed: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(parsed.agility_laps, 0);
    }

    #[test]
    fn xp_mirrors_into_highscores() {
        let db = Db::open_in_memory().unwrap();
        let account = create_account(&db, "hs", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        save.xp[0] = 500;
        save.xp[1] = 300;
        save.levels[0] = 5;
        save.levels[1] = 4;
        store_save(&db, account.uid, &save).unwrap();

        let (total_level, total_xp, xp0): (i64, i64, i64) = db
            .with_conn(|c| {
                Ok(c.query_row(
                    "SELECT total_level, total_xp, xp_0 FROM highscores WHERE UID = ?1",
                    [account.uid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?)
            })
            .unwrap();
        // default save has levels summing to 23*1+10-1... compute from save
        assert_eq!(xp0, 500);
        assert_eq!(total_xp, save.xp.iter().map(|&x| x as i64).sum::<i64>());
        assert_eq!(
            total_level,
            save.levels.iter().map(|&l| l as i64).sum::<i64>()
        );
    }

    #[test]
    fn condition_state_persists_and_old_saves_default_to_healthy() {
        let db = Db::open_in_memory().unwrap();
        let account =
            create_account(&db, "sicker", "pw", Rights::Player, IronManMode::None).unwrap();
        let mut save = PlayerSave::default();
        assert_eq!(save.poison_severity, 0);
        assert_eq!(save.disease_hits, 0);
        assert_eq!(save.poison_immunity_ticks, 0);
        assert_eq!(save.freeze_ticks, 0);
        assert_eq!(save.teleblock_ticks, 0);
        save.poison_severity = 20;
        save.poison_ticks = 12;
        save.disease_hits = 9;
        save.disease_ticks = 30;
        save.poison_immunity_ticks = 150;
        save.freeze_ticks = 9;
        save.teleblock_ticks = 500;
        store_save(&db, account.uid, &save).unwrap();
        let loaded = load_save(&db, account.uid).unwrap().unwrap();
        assert_eq!(loaded.poison_severity, 20);
        assert_eq!(loaded.poison_ticks, 12);
        assert_eq!(loaded.disease_hits, 9);
        assert_eq!(loaded.disease_ticks, 30);
        assert_eq!(loaded.poison_immunity_ticks, 150);
        assert_eq!(loaded.freeze_ticks, 9);
        assert_eq!(loaded.teleblock_ticks, 500);

        // old saves written before #75 have none of the condition fields
        let mut old = serde_json::to_value(&save).unwrap();
        let obj = old.as_object_mut().unwrap();
        for field in [
            "poison_severity",
            "poison_ticks",
            "disease_hits",
            "disease_ticks",
            "poison_immunity_ticks",
            "freeze_ticks",
            "teleblock_ticks",
        ] {
            obj.remove(field);
        }
        let parsed: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(parsed.poison_severity, 0);
        assert_eq!(parsed.poison_ticks, 0);
        assert_eq!(parsed.disease_hits, 0);
        assert_eq!(parsed.disease_ticks, 0);
        assert_eq!(parsed.poison_immunity_ticks, 0);
        assert_eq!(parsed.freeze_ticks, 0);
        assert_eq!(parsed.teleblock_ticks, 0);
    }

    #[test]
    fn default_save_starts_in_lumbridge() {
        let save = PlayerSave::default();
        assert_eq!(save.position.x, 3222);
        assert_eq!(save.position.y, 3218);
        assert_eq!(save.levels[3], 10, "hitpoints");
        assert_eq!(save.run_energy, 100);
        assert!(!save.inventory.is_empty(), "starter kit present");
    }
}

#[cfg(test)]
mod trail_compatibility_tests {
    use super::*;

    #[test]
    fn previous_trail_save_defaults_new_catalog_fields() {
        let old = r#"{"read":2725,"puzzle":[1,2,3,4,5,6,7,0,8],"wizard_defeated":true,"completed":[1,2,3],"skill_ticks_left":17,"encounter":null}"#;
        let trails: Trails = serde_json::from_str(old).unwrap();
        assert_eq!(trails.catalog_version, 0);
        assert_eq!(trails.read, Some(2725));
        assert!(trails.wizard_defeated);
        assert_eq!(trails.defeated_clue, None);
        assert_eq!(trails.encounter_clue, None);
        assert_eq!(trails.second_emote, None);
        let json = serde_json::to_string(&trails).unwrap();
        assert_eq!(serde_json::from_str::<Trails>(&json).unwrap(), trails);
    }
}

#[cfg(test)]
mod death_plateau_tests {
    use super::*;
    #[test]
    fn death_plateau_bankroll_and_ball_placements_roundtrip_with_old_save_defaults() {
        let mut save = PlayerSave::default();
        save.death_plateau = DeathPlateau {
            source_stages: true,
            harold_money: 150,
            balls: [0, 3113, 3109, 0, 3110, 3111],
        };
        let json = serde_json::to_string(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_str(&json).unwrap();
        assert_eq!(save, loaded);
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("death_plateau");
        let loaded: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.death_plateau, DeathPlateau::default());
    }
}

#[cfg(test)]
mod witch_house_tests {
    use super::*;
    #[test]
    fn witch_house_independent_flags_and_next_form_roundtrip_with_old_save_defaults() {
        let mut save = PlayerSave::default();
        save.witch_house = WitchHouse {
            source_stages: true,
            diary_read: true,
            house: true,
            cellar: true,
            garden: true,
            shed: true,
            magnet_attached: true,
            form: 3,
        };
        save.quests.push((24, 10));
        let json = serde_json::to_string(&save).unwrap();
        assert_eq!(serde_json::from_str::<PlayerSave>(&json).unwrap(), save);
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("witch_house");
        let loaded: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.witch_house, WitchHouse::default());
        let partial: WitchHouse = serde_json::from_str(r#"{"diary_read":true}"#).unwrap();
        assert!(partial.diary_read);
        assert_eq!(partial.form, 0);
    }
}

#[cfg(test)]
mod recruitment_tests {
    use super::*;
    #[test]
    fn recruitment_unlock_gender_and_respawn_roundtrip_and_old_save_defaults() {
        let mut save = PlayerSave::default();
        save.recruitment_drive = RecruitmentDrive {
            source_stages: true,
            original_gender: Some(0),
            gaze_of_saradomin: true,
            falador_respawn: true,
        };
        let json = serde_json::to_string(&save).unwrap();
        let restored: PlayerSave = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.recruitment_drive, save.recruitment_drive);
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old.as_object_mut().unwrap().remove("recruitment_drive");
        let restored: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(restored.recruitment_drive, RecruitmentDrive::default());
    }
}

#[cfg(test)]
mod heroes_tests {
    use super::*;
    #[test]
    fn heroes_independent_task_flags_roundtrip_and_default_for_old_saves() {
        let mut save = PlayerSave::default();
        save.heroes.source_stages = true;
        save.heroes.rock_mined = true;
        save.heroes.phoenix_brief = true;
        save.heroes.cupboard = true;
        save.heroes.side_door = true;
        save.quests.push((21, 4));
        let json = serde_json::to_string(&save).unwrap();
        assert_eq!(serde_json::from_str::<PlayerSave>(&json).unwrap(), save);
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("heroes");
        let loaded: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.heroes, Heroes::default());
        let partial: Heroes = serde_json::from_str(r#"{"rock_mined":true}"#).unwrap();
        assert!(partial.rock_mined);
        assert!(!partial.cupboard);
    }
    #[test]
    fn lost_city_source_stage_marker_roundtrips_and_old_saves_default() {
        let mut save = PlayerSave::default();
        save.lost_city.source_stages = true;
        save.quests.push((28, 21));
        let json = serde_json::to_string(&save).unwrap();
        assert_eq!(serde_json::from_str::<PlayerSave>(&json).unwrap(), save);
        let mut old = serde_json::to_value(&save).unwrap();
        old.as_object_mut().unwrap().remove("lost_city");
        let parsed: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(parsed.lost_city, LostCity::default());
    }
}

#[cfg(test)]
mod gertrude_tests {
    use super::*;
    #[test]
    fn gertrude_clue_and_source_stages_roundtrip_and_old_saves_default() {
        let mut save = PlayerSave::default();
        save.quests = vec![(27, 40)];
        save.gertrude = GertrudeCat {
            source_stages: true,
            kitten_heard: true,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.gertrude, save.gertrude);
        assert_eq!(loaded.quests, save.quests);
        value.as_object_mut().unwrap().remove("gertrude");
        let old: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(old.gertrude, GertrudeCat::default());
    }
}

#[cfg(test)]
mod priest_in_peril_tests {
    use super::*;
    #[test]
    fn priest_in_peril_source_flags_substitutions_and_essence_roundtrip() {
        let mut save = PlayerSave::default();
        save.quests.push((204, 18));
        save.priest_in_peril = PriestInPeril {
            source_stages: true,
            key_taken: true,
            monuments: 21,
            essence_remaining: 23,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.priest_in_peril, save.priest_in_peril);
        value.as_object_mut().unwrap().remove("priest_in_peril");
        let old: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(old.priest_in_peril, PriestInPeril::default());
    }
}

#[cfg(test)]
mod family_crest_tests {
    use super::*;
    #[test]
    fn family_crest_defaults_and_remembered_conversion_roundtrip() {
        let mut save = PlayerSave::default();
        save.family_crest = FamilyCrest {
            source_stages: true,
            gauntlets: 776,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.family_crest, save.family_crest);
        value.as_object_mut().unwrap().remove("family_crest");
        let legacy: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.family_crest, FamilyCrest::default());
    }
}

#[cfg(test)]
mod tears_tests {
    use super::*;
    #[test]
    fn tears_snapshots_and_preparation_roundtrip_legacy_default() {
        let mut save = PlayerSave::default();
        save.tears_of_guthix = TearsOfGuthix {
            source_stages: true,
            rope_attached: true,
            oil_ready: true,
            last_played: Some(123),
            previous_xp: 456,
            previous_qp: 44,
        };
        save.activities.bert_next = 789;
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.tears_of_guthix, save.tears_of_guthix);
        assert_eq!(loaded.activities.bert_next, 789);
        value.as_object_mut().unwrap().remove("tears_of_guthix");
        value["activities"]
            .as_object_mut()
            .unwrap()
            .remove("bert_next");
        let legacy: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.tears_of_guthix, TearsOfGuthix::default());
        assert_eq!(legacy.activities.bert_next, 0);
    }
}

/// Original Golem source stages and independently persistent puzzle progress.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Golem {
    pub source_stages: bool,
    pub clay_used: u8,
    pub letter_read: bool,
    pub notes_read: bool,
    pub statuette_placed: bool,
    pub rotations: [u8; 4],
    pub rotations_initialized: bool,
    pub door_open: bool,
    pub seen_demon: bool,
    pub gems_taken: bool,
}
#[cfg(test)]
mod golem_tests {
    use super::*;
    #[test]
    fn golem_save_roundtrip_and_legacy_default() {
        let mut save = PlayerSave::default();
        save.golem = Golem {
            source_stages: true,
            clay_used: 4,
            letter_read: true,
            notes_read: true,
            statuette_placed: true,
            rotations: [1, 1, 0, 0],
            rotations_initialized: true,
            door_open: true,
            seen_demon: true,
            gems_taken: true,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.golem, save.golem);
        value.as_object_mut().unwrap().remove("golem");
        let legacy: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.golem, Golem::default());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NatureSpiritState {
    pub source_stages: bool,
    pub fungus_placed: bool,
    pub card_placed: bool,
    pub ghasts_killed: u8,
}

#[cfg(test)]
mod jungle_potion_tests {
    use super::*;
    #[test]
    fn jungle_potion_save_marker_roundtrip_and_old_json_defaults() {
        let mut save = PlayerSave::default();
        save.jungle_potion.source_stages = true;
        save.quests.push((38, 8));
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert!(loaded.jungle_potion.source_stages);
        assert!(loaded.quests.contains(&(38, 8)));
        value.as_object_mut().unwrap().remove("jungle_potion");
        let old: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(old.jungle_potion, JunglePotion::default());
    }
}

#[cfg(test)]
mod tribal_totem_tests {
    use super::*;
    #[test]
    fn tribal_totem_save_defaults_and_roundtrip() {
        let mut save = PlayerSave::default();
        save.tribal_totem = TribalTotem {
            source_stages: true,
            book_read: true,
            door_unlocked: true,
            stairs_checked: true,
            chest_open: true,
        };
        save.quests.push((39, 35));
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.tribal_totem, save.tribal_totem);
        assert_eq!(loaded.quests, save.quests);
        value.as_object_mut().unwrap().remove("tribal_totem");
        let old: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(old.tribal_totem, TribalTotem::default());
    }
}

/// Source miniquest attributes; bits: Valdez, Rennard, Kharrim, Lennissa, Dhalak, Viggora.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CurseOfZaros {
    pub source_stages: bool,
    pub path: u8,
    pub spoken: u8,
    pub monastery_joined: bool,
}
#[cfg(test)]
mod curse_of_zaros_tests {
    use super::*;
    #[test]
    fn curse_of_zaros_save_roundtrip_and_legacy_default() {
        let mut save = PlayerSave::default();
        save.curse_of_zaros = CurseOfZaros {
            source_stages: true,
            path: 3,
            spoken: 63,
            monastery_joined: true,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayerSave>(value.clone())
                .unwrap()
                .curse_of_zaros,
            save.curse_of_zaros
        );
        value.as_object_mut().unwrap().remove("curse_of_zaros");
        assert_eq!(
            serde_json::from_value::<PlayerSave>(value)
                .unwrap()
                .curse_of_zaros,
            CurseOfZaros::default()
        );
    }
}

/// Original Dig Site progression; missing legacy data is migrated by Player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Digsite {
    pub source_stages: bool,
    pub students_requested: u8,
    pub answers: [u8; 3],
    pub tea_given: bool,
    pub opal_requested: bool,
    pub ropes: [bool; 2],
    pub chest_open: bool,
    pub barrel_open: bool,
    /// Deterministic native quest-find sequence, preserved across relog.
    pub pans: u32,
}
#[cfg(test)]
mod digsite_tests {
    use super::*;
    #[test]
    fn digsite_save_roundtrip_and_legacy_default() {
        let mut s = PlayerSave::default();
        s.digsite = Digsite {
            source_stages: true,
            students_requested: 7,
            answers: [7, 5, 3],
            tea_given: true,
            opal_requested: true,
            ropes: [true, false],
            chest_open: true,
            barrel_open: true,
            pans: 17,
        };
        let mut v = serde_json::to_value(&s).unwrap();
        let saved: PlayerSave = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(s.digsite, saved.digsite);
        v.as_object_mut().unwrap().remove("digsite");
        let legacy: PlayerSave = serde_json::from_value(v).unwrap();
        assert_eq!(legacy.digsite, Digsite::default());
    }
}

#[cfg(test)]
mod barbarian_training_tests {
    use super::*;
    #[test]
    fn barbarian_training_roundtrip_and_legacy_defaults() {
        let mut save = PlayerSave::default();
        save.barbarian_training = BarbarianTraining {
            source_stages: true,
            stages: [0, 1, 2, 3, 1, 2, 3],
            spear_rejected: true,
            prayer_bonus: 17,
            whirlpool_warned: true,
        };
        let mut value = serde_json::to_value(&save).unwrap();
        let loaded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.barbarian_training, save.barbarian_training);
        value.as_object_mut().unwrap().remove("barbarian_training");
        let legacy: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.barbarian_training, BarbarianTraining::default());
    }
}

#[cfg(test)]
mod rag_bones_tests {
    use super::*;
    #[test]
    fn rag_bones_save_independent_handins_and_loaded_timer_roundtrip() {
        let mut s = PlayerSave::default();
        s.rag_and_bone_man = RagAndBoneMan {
            source_stages: true,
            submitted: 0b10100101,
            logs: true,
            pot: Some(2),
            remaining: 17,
            ready: false,
        };
        let mut value = serde_json::to_value(&s).unwrap();
        let decoded: PlayerSave = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(s.rag_and_bone_man, decoded.rag_and_bone_man);
        value.as_object_mut().unwrap().remove("rag_and_bone_man");
        let legacy: PlayerSave = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.rag_and_bone_man, RagAndBoneMan::default());
    }
}
