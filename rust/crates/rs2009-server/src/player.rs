//! Player model — the live in-memory counterpart of `rs2009_db::PlayerSave`.

use crate::skills::SkillSet;

use rs2009_db::accounts::{IronManMode, Rights};
use rs2009_db::saves::{Appearance, ItemStack, PlayerSave, Position};
use rs2009_protocol::packets::skill_id;
use std::collections::VecDeque;

/// A skilling action in progress (clicked object).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillAction {
    pub obj_id: u16,
    pub target: Position,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Interaction {
    Talk(u16),
    CapeShop(u16),
    Object(u16, u16),
}

/// A logged-in player.
#[derive(Debug, Clone)]
pub struct Player {
    pub uid: i64,
    pub username: String,
    pub social: rs2009_db::saves::Social,
    pub spirit_tree: Option<(u16, u64)>,
    pub farm: rs2009_db::farming::Farm,
    pub(crate) pending_farm: Option<crate::world::farming::Menu>,
    pub(crate) skilling_games: crate::world::skilling_games::Progress,
    pub(crate) pending_travel: Option<crate::world::travel::Menu>,
    pub rights: Rights,
    pub iron_man_mode: IronManMode,
    pub position: Position,
    pub appearance: Appearance,
    pub tutorial_step: Option<u8>,
    pub(crate) tutorial_talking: Option<(u16, u8)>,
    pub(crate) tutorial_smithing: bool,
    pub skills: SkillSet,
    pub inventory: Vec<ItemStack>,
    pub equipment: Vec<ItemStack>,
    pub bank: Vec<ItemStack>,
    pub bank_settings: rs2009_db::saves::BankSettings,
    pub client_options: Option<rs2009_protocol::options::Options>,
    pub bank_unlocked: bool,
    pub bank_tab: u8,
    pub deposit_only: bool,
    /// Run energy 0..100.
    pub run_energy: u8,
    /// True once the session handshake has completed (used by net).
    pub online_since_tick: u64,
    /// Walk destination chosen by the player (click-to-walk).
    pub walk_target: Option<Position>,
    /// A*-computed steps toward the walk destination.
    pub walk_path: VecDeque<Position>,
    pub(crate) on_arrival: Option<Interaction>,
    /// Whether the current walk uses the run speed.
    pub running: bool,
    /// Current hitpoints (regenerates; max from the Hitpoints level).
    pub current_hp: i32,
    /// NPC world index being meleed.
    pub combat_target: Option<u16>,
    /// Skilling object being worked (tree / rock / fishing spot).
    pub skill_action: Option<SkillAction>,
    /// Ticks until the next skilling success roll.
    pub skilling_cooldown: u8,
    pub combat_settings: rs2009_protocol::packets::CombatSettings,
    /// Ticks until the next player swing at the current weapon's speed.
    pub combat_cooldown: u8,
    /// Ticks until the NPC retaliates again.
    pub npc_hit_cooldown: u8,
    /// Last energy value pushed to the client (255 = never sent).
    pub last_sent_energy: u8,
    /// Open dialogue: (npc index, quest id, node id).
    pub dialogue: Option<(u16, u8, u8)>,
    /// End tick of a temporary skillcape boost and perk cooldown.
    pub(crate) cape_until: u64,
    /// Shared shop index, or a personal offer after the fixed shop table.
    pub shop_open: Option<usize>,
    /// Quest stages by id (0 = not started, 100 = complete).
    pub quests: std::collections::HashMap<u8, u8>,
    /// Quest points earned.
    pub quest_points: u16,
    /// Learned by reading scroll 1505; independent of the quest stage.
    pub ardougne_teleport: bool,
    pub tears_at: u64,
    pub(crate) tears_of_guthix: rs2009_db::saves::TearsOfGuthix,
    pub(crate) tears_session: Option<crate::world::adventures::tears_of_guthix::Session>,
    pub(crate) death_plateau: rs2009_db::saves::DeathPlateau,
    pub(crate) heroes: rs2009_db::saves::Heroes,
    pub(crate) witch_house: rs2009_db::saves::WitchHouse,
    pub(crate) gertrude: rs2009_db::saves::GertrudeCat,
    pub(crate) lost_city: rs2009_db::saves::LostCity,
    pub(crate) priest_in_peril: rs2009_db::saves::PriestInPeril,
    pub(crate) nature_spirit: rs2009_db::saves::NatureSpiritState,
    pub(crate) nature_spirit_dialogue_generation: u64,
    pub(crate) nature_spirit_ghast: Option<(u16, u64)>,
    pub(crate) jungle_potion: rs2009_db::saves::JunglePotion,
    pub(crate) jungle_search: Option<crate::world::adventures::jungle_potion::Search>,
    pub(crate) jungle_dialogue_generation: u64,
    pub(crate) family_crest: rs2009_db::saves::FamilyCrest,
    pub(crate) curse_of_zaros: rs2009_db::saves::CurseOfZaros,
    pub(crate) curse_menu: Option<crate::world::adventures::curse_of_zaros::Menu>,
    pub(crate) golem: rs2009_db::saves::Golem,
    pub(crate) digsite: rs2009_db::saves::Digsite,
    pub(crate) digsite_trial: crate::world::adventures::digsite::Interaction,
    pub(crate) rag_and_bone_man: rs2009_db::saves::RagAndBoneMan,
    pub(crate) rag_trial: crate::world::adventures::rag_and_bone_man::Interaction,
    pub(crate) tribal_totem: rs2009_db::saves::TribalTotem,
    pub(crate) barbarian_training: rs2009_db::saves::BarbarianTraining,
    pub(crate) barbarian_trial: crate::world::adventures::barbarian_training::Interaction,
    pub(crate) tribal_trial: crate::world::adventures::tribal_totem::Interaction,
    pub(crate) golem_trial: crate::world::adventures::golem::Encounter,
    pub(crate) crest_trial: crate::world::adventures::family_crest::Encounter,
    pub(crate) priest_dialogue_generation: u64,
    pub(crate) lost_spirit: Option<u16>,
    pub(crate) lost_shamus_until: u64,
    pub(crate) recruitment_drive: rs2009_db::saves::RecruitmentDrive,
    pub(crate) recruitment: crate::world::adventures::recruitment_drive::Trial,
    pub(crate) troll_stronghold: rs2009_db::saves::TrollStronghold,
    pub(crate) witch_mouse_until: u64,
    pub(crate) witch_experiment: Option<u16>,
    pub unlocked_music: std::collections::BTreeSet<u16>,
    pub diaries: rs2009_db::saves::Diaries,
    pub slayer: rs2009_db::saves::Slayer,
    pub(crate) hunt: crate::world::hunter::Hunt,
    pub(crate) trails: rs2009_db::saves::Trails,
    pub(crate) arenas: rs2009_db::saves::Arenas,
    pub(crate) competition: rs2009_db::saves::Competition,
    pub(crate) activities: rs2009_db::saves::Activities,
    pub(crate) next_star_swing: u64,
    pub(crate) encounter_index: Option<u16>,
    pub house: Option<rs2009_db::construction::House>,
    pub(crate) house_visit: Option<crate::world::construction::Visit>,
    pub(crate) summoning: rs2009_db::saves::Summoning,
    pub(crate) follower: Option<crate::world::summoning::Follower>,
    /// Remaining prayer points (drained by active prayers).
    pub prayer_points: u8,
    /// Active prayers: bit 0 attack, bit 1 strength, bit 2 defence.
    pub active_prayers: u8,
    pub spellbook: u8,
    pub next_cast: u64,
    /// Autocast catalogue index, or 255 for weapon combat.
    pub spell: u8,
    /// Log chosen with a knife, waiting for the fletching option (#65).
    pub pending_fletch: Option<u16>,
    /// Lamp awaiting a skill choice (#112): (inventory slot, chosen skill
    /// group). `None` group = the group menu is open.
    pub pending_lamp: Option<(u8, Option<u8>)>,
    /// Enchanted jewellery awaiting a destination choice (#107):
    /// (inventory slot, family index into `jewellery::JEWELLERY`).
    pub pending_jewellery: Option<(u8, u8)>,
    /// Boss kill counters (#111), indexed by the family ordinal in
    /// [`crate::bosses::BOSSES`].
    pub boss_kills: [u32; crate::bosses::BOSS_COUNT],
    /// Last darkness overlay id sent to this player (#110); 255 = none sent.
    pub dark_overlay: u8,
    /// God book being filled (#108): index into `godbooks::BOOKS`, or 255.
    pub god_book: u8,
    /// Pages already in that book as a 4-bit mask (#108).
    pub god_pages: u8,
    /// Filled book chosen for the preach menu (#108).
    pub pending_book: Option<u8>,
    /// Jossik's book-sale menu is open (#108).
    pub pending_jossik: bool,
    /// Tick until which the player is stunned by a failed pickpocket (#70).
    pub stunned_until: u64,
    /// Completed Agility course laps (#66), persisted in saves.
    pub agility_laps: u32,
    /// Gnome course obstacle bits passed in the current lap (#66).
    pub course_flags: u8,
    /// Fractional run energy carried between drains/restores (#66).
    pub run_energy_frac: f32,
    /// Poison severity (#75): 0 = not poisoned.
    pub poison_severity: u16,
    /// Ticks until the next poison hit (#75).
    pub poison_ticks: u16,
    /// Remaining disease hits (#75): 0 = healthy.
    pub disease_hits: u8,
    /// Ticks until the next disease hit (#75).
    pub disease_ticks: u16,
    /// Remaining poison immunity ticks (#75).
    pub poison_immunity_ticks: u32,
    /// Remaining movement lock from bind/snare/entangle (#75).
    pub freeze_ticks: u16,
    /// Remaining teleblock ticks (#75).
    pub teleblock_ticks: u16,
}

impl Player {
    /// Builds a live player from a persisted save.
    pub fn from_save(
        uid: i64,
        username: &str,
        rights: Rights,
        iron_man_mode: IronManMode,
        save: &PlayerSave,
        tick: u64,
    ) -> Self {
        let xp = save.xp.map(|x| x.max(0) as u32);
        // Condensed legacy stages do not certify any original quest objective.
        let mut save = save.clone();
        Self::migrate_nature_spirit(&mut save);
        Self::migrate_digsite(&mut save);
        Self::migrate_tribal_totem(&mut save);
        Self::migrate_rag_bones(&mut save);
        Self::migrate_barbarian_training(&mut save);
        Self::migrate_curse_of_zaros(&mut save);
        if !save.death_plateau.source_stages {
            save.quests.retain(|&(id, stage)| id != 20 || stage == 100);
            save.death_plateau.source_stages = true;
        }
        if !save.lost_city.source_stages {
            save.quests.retain(|&(id, stage)| id != 28 || stage == 100);
            save.lost_city.source_stages = true;
        }
        save.quests
            .retain(|&(id, stage)| id != 28 || matches!(stage, 0 | 10 | 20 | 21 | 100));
        if !save.priest_in_peril.source_stages {
            save.quests.retain(|&(id, stage)| id != 204 || stage == 100);
            save.priest_in_peril = rs2009_db::saves::PriestInPeril {
                source_stages: true,
                ..Default::default()
            };
        }
        save.quests
            .retain(|&(id, stage)| id != 204 || matches!(stage, 0 | 10..=18 | 100));
        save.priest_in_peril.essence_remaining = save.priest_in_peril.essence_remaining.min(50);
        save.priest_in_peril.monuments &= 0x3f;
        if !save.tears_of_guthix.source_stages {
            save.quests.retain(|&(id, stage)| id != 31 || stage == 100);
            save.tears_of_guthix.source_stages = true;
            if save.tears_at > 0 {
                // Translate the legacy next-use instant to the six-day rule,
                // preserving its remaining wait rather than shortening it.
                save.tears_of_guthix.last_played = Some(save.tears_at.saturating_sub(6 * 86400));
                save.tears_of_guthix.previous_xp = xp.iter().map(|&v| u64::from(v)).sum();
                save.tears_of_guthix.previous_qp = save.quest_points;
            }
        }
        save.quests
            .retain(|&(id, stage)| id != 31 || matches!(stage, 0 | 1 | 100));
        if save.position.plane == 2
            && (3253..=3262).contains(&save.position.x)
            && (9513..=9522).contains(&save.position.y)
        {
            save.position = Position {
                x: 3251,
                y: 9516,
                plane: 2,
            };
        }
        if !save.golem.source_stages {
            save.quests.retain(|&(id, stage)| id != 207 || stage == 100);
            save.golem = rs2009_db::saves::Golem {
                source_stages: true,
                ..Default::default()
            };
        }
        save.quests
            .retain(|&(id, stage)| id != 207 || matches!(stage, 0..=8 | 100));
        save.golem.clay_used = save.golem.clay_used.min(4);
        for rotation in &mut save.golem.rotations {
            *rotation &= 1;
        }
        if !save.jungle_potion.source_stages {
            save.quests.retain(|&(id, stage)| id != 38 || stage == 100);
            save.jungle_potion.source_stages = true;
        }
        save.quests
            .retain(|&(id, stage)| id != 38 || matches!(stage, 0..=11 | 100));
        if !save.family_crest.source_stages {
            save.quests.retain(|&(id, stage)| id != 32 || stage == 100);
            save.family_crest.source_stages = true;
            if let Some(item) = save
                .inventory
                .iter()
                .chain(&save.equipment)
                .chain(&save.bank)
                .find(|item| (775..=778).contains(&item.id) && item.amount > 0)
            {
                save.family_crest.gauntlets = item.id;
            }
        }
        save.quests
            .retain(|&(id, stage)| id != 32 || matches!(stage, 0 | 10..=20 | 100));
        if !(775..=778).contains(&save.family_crest.gauntlets) {
            save.family_crest.gauntlets = 778;
        }
        if !save.gertrude.source_stages {
            save.quests.retain(|&(id, stage)| id != 27 || stage == 100);
            save.gertrude.source_stages = true;
        }
        save.quests.retain(|&(id, stage)| {
            id != 27 || matches!(stage, 0 | 10 | 20 | 30 | 40 | 50 | 60 | 100)
        });
        if !save.witch_house.source_stages {
            save.quests.retain(|&(id, stage)| id != 24 || stage == 100);
            save.witch_house.source_stages = true;
        }
        if !save.recruitment_drive.source_stages {
            save.quests.retain(|&(id, stage)| id != 22 || stage == 100);
            save.recruitment_drive.source_stages = true;
            if save.quests.contains(&(22, 100)) {
                save.recruitment_drive.gaze_of_saradomin = true;
            }
        }
        // A crash/autosave can bypass the normal logout cleanup in the trials.
        if save.quests.contains(&(22, 2))
            && save.position.plane == 0
            && (2432..=2495).contains(&save.position.x)
            && (4928..=4990).contains(&save.position.y)
        {
            save.position = rs2009_db::saves::Position {
                x: 2996,
                y: 3375,
                plane: 0,
            };
            save.inventory.clear();
            save.equipment.clear();
        }
        if !save.troll_stronghold.source_stages {
            save.quests.retain(|&(id, stage)| id != 23 || stage == 100);
            save.troll_stronghold = rs2009_db::saves::TrollStronghold {
                source_stages: true,
                ..Default::default()
            };
        }
        if !save.heroes.source_stages {
            save.quests.retain(|&(id, stage)| id != 21 || stage == 100);
            save.heroes.source_stages = true;
        }
        let mut player = Self {
            uid,
            username: username.to_string(),
            social: save.social.clone(),
            spirit_tree: save.spirit_tree,
            farm: save.farm.clone(),
            pending_farm: None,
            skilling_games: Default::default(),
            pending_travel: None,
            rights,
            iron_man_mode,
            position: save.position,
            appearance: save.appearance.clone(),
            tutorial_step: save.tutorial_step,
            tutorial_talking: None,
            tutorial_smithing: false,
            skills: SkillSet::from_xp(xp),
            inventory: save.inventory.clone(),
            equipment: save.equipment.clone(),
            bank: save.bank.clone(),
            bank_settings: save.bank_settings.clone(),
            client_options: save
                .client_options
                .and_then(|data| rs2009_protocol::options::Options::decode(&data)),
            bank_unlocked: false,
            bank_tab: 0,
            deposit_only: false,
            run_energy: save.run_energy,
            online_since_tick: tick,
            walk_target: None,
            walk_path: VecDeque::new(),
            on_arrival: None,
            running: false,
            current_hp: 0,
            combat_target: None,
            skill_action: None,
            skilling_cooldown: 0,
            combat_settings: rs2009_protocol::packets::CombatSettings {
                energy: save.special_energy.min(100),
                ..Default::default()
            },
            combat_cooldown: 0,
            npc_hit_cooldown: 0,
            last_sent_energy: 255,
            dialogue: None,
            cape_until: 0,
            shop_open: None,
            quests: save.quests.iter().copied().collect(),
            quest_points: save.quest_points,
            // Older completed characters already had direct teleport access.
            // An explicit false in a new save must never receive this migration.
            ardougne_teleport: save.ardougne_teleport.unwrap_or_else(|| {
                save.quests.contains(&(
                    crate::quests::quest_id::PLAGUE_CITY,
                    crate::quests::STAGE_COMPLETE,
                ))
            }),
            tears_at: save.tears_at,
            tears_of_guthix: save.tears_of_guthix.clone(),
            tears_session: None,
            death_plateau: save.death_plateau.clone(),
            witch_house: save.witch_house.clone(),
            gertrude: save.gertrude.clone(),
            lost_city: save.lost_city.clone(),
            priest_in_peril: save.priest_in_peril.clone(),
            jungle_potion: save.jungle_potion.clone(),
            jungle_search: None,
            jungle_dialogue_generation: 0,
            family_crest: save.family_crest.clone(),
            curse_of_zaros: save.curse_of_zaros.clone(),
            curse_menu: None,
            golem: save.golem.clone(),
            digsite: save.digsite.clone(),
            digsite_trial: Default::default(),
            tribal_totem: save.tribal_totem.clone(),
            rag_and_bone_man: save.rag_and_bone_man.clone(),
            rag_trial: Default::default(),
            barbarian_training: save.barbarian_training.clone(),
            barbarian_trial: Default::default(),
            tribal_trial: Default::default(),
            golem_trial: Default::default(),
            nature_spirit: save.nature_spirit.clone(),
            nature_spirit_dialogue_generation: 0,
            nature_spirit_ghast: None,
            crest_trial: Default::default(),
            priest_dialogue_generation: 0,
            lost_spirit: None,
            lost_shamus_until: 0,
            recruitment_drive: save.recruitment_drive.clone(),
            recruitment: Default::default(),
            troll_stronghold: save.troll_stronghold.clone(),
            heroes: save.heroes.clone(),
            witch_mouse_until: 0,
            witch_experiment: None,
            unlocked_music: save.unlocked_music.clone(),
            diaries: save.diaries.clone(),
            slayer: save.slayer,
            hunt: crate::world::hunter::Hunt::recover(&save.hunter_gear),
            trails: save.trails.clone(),
            arenas: save.arenas,
            competition: save.competition,
            activities: save.activities,
            next_star_swing: 0,
            encounter_index: None,
            house: save.house.clone(),
            house_visit: None,
            summoning: save.summoning.clone(),
            follower: None,
            prayer_points: xp[skill_id::PRAYER].max(0) as u8, // level-derived; refined below
            active_prayers: 0,
            spell: 255,
            spellbook: if save.spellbook <= 2 {
                save.spellbook
            } else {
                0
            },
            next_cast: 0,
            pending_fletch: None,
            pending_lamp: None,
            pending_jewellery: None,
            boss_kills: {
                let mut counts = [0u32; crate::bosses::BOSS_COUNT];
                for (boss, kills) in save.boss_kills.iter() {
                    if let Some(slot) = counts.get_mut(*boss as usize) {
                        *slot = *kills;
                    }
                }
                counts
            },
            dark_overlay: 255,
            god_book: save.god_book,
            god_pages: save.god_pages,
            pending_book: None,
            pending_jossik: false,
            stunned_until: 0,
            agility_laps: save.agility_laps,
            course_flags: 0,
            run_energy_frac: 0.0,
            poison_severity: save.poison_severity,
            poison_ticks: save.poison_ticks,
            disease_hits: save.disease_hits,
            disease_ticks: save.disease_ticks,
            poison_immunity_ticks: save.poison_immunity_ticks,
            freeze_ticks: save.freeze_ticks,
            teleblock_ticks: save.teleblock_ticks,
        };
        player.discover_music();
        player.migrate_trails();
        player.trim_capes();
        player.recover_traps();
        player.current_hp = player.max_hp();
        // prayer points track the prayer level (cap 99)
        player.prayer_points = player.skills.levels()[skill_id::PRAYER];
        player
    }

    /// Serializes back to a save (for persistence on logout/shutdown).
    pub fn to_save(&self) -> PlayerSave {
        PlayerSave {
            social: self.social.clone(),
            spirit_tree: self.spirit_tree,
            farm: self.farm.clone(),
            house: self.house.clone(),
            position: self
                .house_visit
                .filter(|v| v.contains(self.position))
                .map_or(self.position, |v| v.outside),
            appearance: self.appearance.clone(),
            tutorial_step: self.tutorial_step,
            // Save earned levels for the highscores, excluding temporary cape boosts.
            levels: self.skills.levels().map(|level| level.min(99)),
            xp: self.skills.xp.map(|x| x.min(i32::MAX as u32) as i32),
            inventory: self.inventory.clone(),
            equipment: self.equipment.clone(),
            bank: self.bank.clone(),
            bank_settings: self.bank_settings.clone(),
            client_options: self.client_options.map(|o| o.bytes()),
            run_energy: self.run_energy,
            special_energy: self.combat_settings.energy,
            spellbook: self.spellbook,
            quests: self.quests.iter().map(|(q, s)| (*q, *s)).collect(),
            quest_points: self.quest_points,
            ardougne_teleport: Some(self.ardougne_teleport),
            tears_at: self.tears_at,
            tears_of_guthix: self.tears_of_guthix.clone(),
            death_plateau: self.death_plateau.clone(),
            witch_house: self.witch_house.clone(),
            gertrude: self.gertrude.clone(),
            lost_city: self.lost_city.clone(),
            priest_in_peril: self.priest_in_peril.clone(),
            jungle_potion: self.jungle_potion.clone(),
            family_crest: self.family_crest.clone(),
            curse_of_zaros: self.curse_of_zaros.clone(),
            golem: self.golem.clone(),
            digsite: self.digsite.clone(),
            tribal_totem: self.tribal_totem.clone(),
            rag_and_bone_man: self.rag_and_bone_man.clone(),
            barbarian_training: self.barbarian_training.clone(),
            nature_spirit: self.nature_spirit.clone(),
            recruitment_drive: self.recruitment_drive.clone(),
            troll_stronghold: self.troll_stronghold.clone(),
            heroes: self.heroes.clone(),
            unlocked_music: self.unlocked_music.clone(),
            diaries: self.diaries.clone(),
            slayer: self.slayer,
            hunter_gear: self.hunt.returns(),
            trails: self.trails.clone(),
            arenas: self.arenas,
            competition: self.competition,
            activities: self.activities,
            summoning: self.summoning.clone(),
            boss_kills: self
                .boss_kills
                .iter()
                .enumerate()
                .filter(|(_, kills)| **kills > 0)
                .map(|(boss, kills)| (boss as u8, *kills))
                .collect(),
            god_book: self.god_book,
            god_pages: self.god_pages,
            agility_laps: self.agility_laps,
            poison_severity: self.poison_severity,
            poison_ticks: self.poison_ticks,
            disease_hits: self.disease_hits,
            disease_ticks: self.disease_ticks,
            poison_immunity_ticks: self.poison_immunity_ticks,
            freeze_ticks: self.freeze_ticks,
            teleblock_ticks: self.teleblock_ticks,
        }
    }

    /// Records one kill of a tracked boss family and returns the new count.
    pub fn record_boss_kill(&mut self, boss: usize) -> u32 {
        let slot = &mut self.boss_kills[boss];
        *slot = slot.saturating_add(1);
        *slot
    }

    /// Consumes run energy for a distance using the upstream 0.55 a tile
    /// rate (#66, `WalkingQueue.getEnergyDrainRate`).
    pub fn drain_run_energy(&mut self, tiles: usize) {
        let exact = self.run_energy as f32 + self.run_energy_frac
            - crate::agility::ENERGY_DRAIN_PER_TILE * tiles as f32;
        let exact = exact.max(0.0);
        self.run_energy = exact.floor() as u8;
        self.run_energy_frac = if self.run_energy == 0 {
            0.0
        } else {
            exact - self.run_energy as f32
        };
    }

    /// Restores run energy every tick at the upstream rate
    /// `100 / ((175 - Agility) / 0.6)` (#66).
    pub fn energy_tick(&mut self, _tick: u64) {
        if self.run_energy >= 100 {
            self.run_energy_frac = 0.0;
            return;
        }
        let agility = self.skills.levels()[skill_id::AGILITY];
        let exact = self.run_energy as f32
            + self.run_energy_frac
            + crate::agility::energy_restore_per_tick(agility);
        if exact >= 100.0 {
            self.run_energy = 100;
            self.run_energy_frac = 0.0;
        } else {
            self.run_energy = exact.floor() as u8;
            self.run_energy_frac = exact - self.run_energy as f32;
        }
    }

    /// The classic inventory size (4 rows of 7 slots).
    pub const INVENTORY_CAPACITY: usize = 28;

    /// True for items that merge into one stack (coins, runes, arrows).
    pub fn stackable(item_id: u16) -> bool {
        if matches!(
            item_id,
            rs2009_protocol::competition::TICKET | rs2009_protocol::competition::TOKEN
        ) {
            return true;
        }
        if matches!(item_id, 8951 | 13650 | 2958) {
            return true;
        }
        if matches!(item_id, rs2009_protocol::activities::DUST | 445)
            || item_id == crate::world::ITEM_STEEL_NAILS
            || crate::world::summoning::stackable(item_id)
        {
            return true;
        }
        matches!(item_id, 299 | 314 | 10033 | 10034 | 10087..=10091 | 10105 | 10109 | 995 | 554..=566 | 9075 | 5096..=5106 | 5280..=5324 | 12148 | 12176 | 14589)
            || crate::ranged::stackable(item_id)
    }

    /// Adds an item to the inventory, stacking when possible. Returns false
    /// when there is no free slot.
    pub fn add_item(&mut self, id: u16, amount: u32) -> bool {
        if Self::stackable(id) {
            for stack in &mut self.inventory {
                if stack.id == id {
                    stack.amount = stack.amount.saturating_add(amount);
                    return true;
                }
            }
        }
        if self.inventory.len() >= Self::INVENTORY_CAPACITY {
            return false;
        }
        self.inventory.push(ItemStack { id, amount });
        true
    }

    /// Counts backpack contents for transactions that consume inventory items.
    pub(crate) fn inventory_count(&self, id: u16) -> u32 {
        self.inventory
            .iter()
            .filter(|s| s.id == id)
            .fold(0u32, |n, s| n.saturating_add(s.amount))
    }

    /// Counts how many of an item the player holds (inventory + equipment).
    pub fn count_item(&self, id: u16) -> u32 {
        self.inventory
            .iter()
            .chain(self.equipment.iter())
            .filter(|s| s.id == id)
            .map(|s| s.amount)
            .sum()
    }

    /// Max hitpoints from the Hitpoints level.
    pub fn max_hp(&self) -> i32 {
        self.skills.levels()[skill_id::HITPOINTS] as i32
    }

    pub(crate) fn cancel_route(&mut self) {
        self.jungle_search = None;
        if self.dialogue.is_some_and(|(_, q, _)| q == 38) {
            self.dialogue = None;
        }
        self.walk_path.clear();
        self.walk_target = None;
        self.on_arrival = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::saves::PlayerSave as DbSave;

    fn save() -> DbSave {
        DbSave::default()
    }

    #[test]
    fn round_trips_through_save() {
        let mut s = save();
        s.position = Position {
            x: 3000,
            y: 3000,
            plane: 2,
        };
        s.run_energy = 55;
        let p = Player::from_save(1, "tester", Rights::Player, IronManMode::None, &s, 0);
        assert_eq!(p.position.plane, 2);
        assert_eq!(p.run_energy, 55);
        let back = p.to_save();
        assert_eq!(back.position, s.position);
        assert_eq!(back.run_energy, 55);
        assert_eq!(back.levels[3], 10);
    }

    #[test]
    fn ardougne_scroll_flag_migrates_only_legacy_completed_saves() {
        let mut json = serde_json::to_value(save()).unwrap();
        json.as_object_mut().unwrap().remove("ardougne_teleport");
        let mut legacy: DbSave = serde_json::from_value(json).unwrap();
        assert_eq!(legacy.ardougne_teleport, None);
        for stage in [0, 1, crate::quests::STAGE_COMPLETE] {
            legacy.quests = vec![(crate::quests::quest_id::PLAGUE_CITY, stage)];
            let p = Player::from_save(1, "old", Rights::Player, IronManMode::None, &legacy, 0);
            assert_eq!(p.ardougne_teleport, stage == crate::quests::STAGE_COMPLETE);
            assert_eq!(p.to_save().ardougne_teleport, Some(p.ardougne_teleport));
        }
        for learned in [false, true] {
            legacy.ardougne_teleport = Some(learned);
            let p = Player::from_save(1, "new", Rights::Player, IronManMode::None, &legacy, 0);
            assert_eq!(p.ardougne_teleport, learned);
        }
    }

    #[test]
    fn energy_drains_and_regen() {
        let mut p = Player::from_save(1, "t", Rights::Player, IronManMode::None, &save(), 0);
        // upstream drain: 0.55 a tile -> 100 - 16.5 = 83.5 -> shown as 83
        p.drain_run_energy(30);
        assert_eq!(p.run_energy, 83);
        // level 1 restore: 60 / (175 - 1) = 0.3448 a tick
        for tick in 1..=10 {
            p.energy_tick(tick);
        }
        assert_eq!(p.run_energy, 86, "83.5 + 10 * 0.3448 = 86.95");
        for tick in 11..=90 {
            p.energy_tick(tick);
        }
        assert_eq!(p.run_energy, 100);
    }

    #[test]
    fn energy_restore_scales_with_agility() {
        let save = save();
        let mut low = Player::from_save(1, "low", Rights::Player, IronManMode::None, &save, 0);
        let mut high = Player::from_save(2, "high", Rights::Player, IronManMode::None, &save, 0);
        low.run_energy = 50;
        high.run_energy = 50;
        high.skills.add_xp(skill_id::AGILITY, 13_034_431.0, 1.0);
        for tick in 1..=20 {
            low.energy_tick(tick);
            high.energy_tick(tick);
        }
        assert!(
            high.run_energy > low.run_energy,
            "agility speeds energy restore"
        );
        // low: 50 + 20 * 0.3448 = 56.9 -> 56; high (99): 50 + 20 * 0.7895 = 65.8 -> 65
        assert_eq!(low.run_energy, 56);
        assert_eq!(high.run_energy, 65);
    }

    #[test]
    fn add_item_stacks_and_fills() {
        let mut p = Player::from_save(1, "t", Rights::Player, IronManMode::None, &save(), 0);
        p.inventory.clear();
        assert!(p.add_item(995, 40));
        assert!(p.add_item(995, 2));
        assert_eq!(p.inventory.last().unwrap().amount, 42, "coins stack");
        assert_eq!(p.inventory.len(), 1);
        // bones never stack
        assert!(p.add_item(526, 1));
        assert!(p.add_item(526, 1));
        assert_eq!(p.count_item(526), 2);
        assert_eq!(p.inventory.len(), 3);
        // fill to the cap
        while p.add_item(526, 1) {}
        assert_eq!(p.inventory.len(), Player::INVENTORY_CAPACITY);
        assert!(!p.add_item(1351, 1), "inventory full refuses more");
    }
}
