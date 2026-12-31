//! The Tutorial Island stage machine from the 2009scape server's
//! `content/region/misc/tutisland` (TutorialStage, TutorialListeners and
//! TutorialEventReceivers). Use the existing native skill/combat actions
//! and the scene's original objects, rather than warping between lessons.

use super::{chebyshev, LiveNpc, LiveObject, Player, Position, WorldState};
use rs2009_db::saves::ItemStack;
use rs2009_protocol::packets::{self, CharacterDesign, DialogueView};
use rs2009_protocol::tutorial::{tab, FINAL_STAGE};

pub(super) const START: Position = pos(3094, 3107);
const SKIP_DESTINATION: Position = pos(3141, 3089);
const MAINLAND: Position = pos(3233, 3230);
const ISLAND: &[(i32, i32)] = &[(47, 47), (47, 48), (48, 47), (48, 48), (48, 148), (49, 48)];

const fn pos(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}

pub(super) fn on_island(tile: Position) -> bool {
    ISLAND.contains(&(i32::from(tile.x / 64), i32::from(tile.y / 64)))
}

pub(super) fn tutor_name(npc: u16) -> Option<&'static str> {
    Some(match npc {
        945 => "RuneScape Guide",
        943 => "Survival Expert",
        942 => "Master Chef",
        949 => "Quest Guide",
        948 => "Mining Instructor",
        944 => "Combat Instructor",
        947 => "Financial Advisor",
        954 => "Brother Brace",
        946 => "Magic Instructor",
        2796 => "Skippy",
        _ => return None,
    })
}

pub(super) fn respawn(player: &Player) -> Option<Position> {
    player.tutorial_step.map(|_| player.position)
}

pub(super) fn is_door(id: u16) -> bool {
    (3014..=3026).contains(&id)
}

fn is_object(tile: Position, id: u16) -> bool {
    is_door(id)
        || matches!(id, 3028..=3031 | 3033..=3036 | 3039 | 3042..=3044 | 2783)
        || ((3119..=3123).contains(&tile.x) && tile.y == 3124 && id == 3045)
}

/// A successful action that the Java tutorial observes (not a generic XP gain).
#[derive(Clone, Copy)]
pub(super) enum Action {
    Tab(u8),
    Scenery(u16),
    Gather(u16),
    CookShrimp(bool),
    FinishingFire,
    Kill(u16, Combat),
    Wear(u16),
    Emote,
    Run,
    Bank,
    Dough,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Combat {
    Melee,
    Ranged,
    Magic,
}

fn advance(step: u8, action: Action) -> Option<u8> {
    use Action::*;
    Some(match (step, action) {
        (1, Tab(tab::OPTIONS)) => 2,
        (3, Scenery(3014)) => 4,
        (5, Tab(tab::INVENTORY)) => 6,
        (6, Scenery(3033..=3036)) => 7,
        (7, Gather(1511)) => 8,
        (8 | 9, FinishingFire) => 10,
        (10, Tab(tab::STATS)) => 11,
        (12, Scenery(952)) => 13,
        (13, Gather(317)) => 14,
        (14, CookShrimp(false)) => 15,
        (15, CookShrimp(true)) => 16,
        (16, Scenery(3015 | 3016)) => 17,
        (17, Scenery(3017)) => 18,
        (19, Dough) => 20,
        (20, Scenery(3039)) => 21,
        (21, Tab(tab::MUSIC)) => 22,
        (22, Scenery(3018)) => 23,
        (23, Tab(tab::EMOTES)) => 24,
        (24, Emote) => 25,
        (25, Run) => 26,
        (26, Scenery(3019)) => 27,
        (27, Tab(tab::QUESTS)) => 28,
        (29, Scenery(3029)) => 30,
        (31, Scenery(3043)) => 33, // the native prospect action is immediate
        (33, Scenery(3042)) => 34,
        (35, Scenery(3043)) => 36,
        (36, Gather(438)) => 37,
        (37, Gather(436)) => 38,
        (38, Gather(2349)) => 40,
        (41, Scenery(2783)) => 42,
        (42, Gather(1205)) => 43,
        (43, Scenery(3020 | 3021)) => 44,
        (45, Tab(tab::EQUIPMENT)) => 46,
        (46, Wear(1205)) => 47,
        (48, Wear(1277 | 1171)) => 49, // both items checked before dispatch
        (49, Tab(tab::COMBAT)) => 50,
        (50, Scenery(3022 | 3023)) => 51,
        (51, Scenery(86)) => 52,
        (52, Kill(86, Combat::Melee)) => 53,
        (54, Kill(86, Combat::Ranged)) => 55,
        (55, Scenery(3030)) => 56,
        (56, Bank) => 57,
        (57, Scenery(3024)) => 58,
        (59, Scenery(3025)) => 60,
        (61, Tab(tab::PRAYER)) => 62,
        (63, Tab(tab::FRIENDS)) => 64,
        (64, Tab(tab::IGNORE)) => 65,
        (66, Scenery(3026)) => 67,
        (68, Tab(tab::MAGIC)) => 69,
        (70, Kill(41, Combat::Magic)) => FINAL_STAGE,
        _ => return None,
    })
}

/// Instructor dialogue and handouts adapted from the upstream dialogue files. The
/// native one-page dialogue carries the line and applies the closing action.
fn conversation(
    step: u8,
    npc: u16,
    player: &Player,
) -> Option<(&'static str, u8, &'static [(u16, u32)])> {
    Some(match (step, npc) {
        (2, 945) => ("Greetings! I see you are a new arrival to this land. My job is to welcome all new visitors. So welcome!", 3, &[]),
        (4, 943) => ("Hello there, newcomer. My name is Brynna. My job is to teach you a few survival tips and tricks. First off we're going to start with the most basic survival skill of all: making a fire. First off we're going to start with the most basic survival skill of all: making a fire.", 5, &[(590, 1), (1351, 1)]),
        (11, 943) => ("Well done! Next we need to get some food in our bellies. We'll need something to cook. There are shrimp in the pond there, so let's catch and cook some.", 12, &[(303, 1)]),
        (5..=16, 943) => ("If you've lost your axe or tinderbox Brynna will give you another.", step, if step >= 12 { &[(590,1), (1351,1), (303,1)] } else { &[(590,1), (1351,1)] }),
        (18, 942) => ("Ah! Welcome, newcomer. I am the Master Chef, Lev. It is here I will teach you how to cook food truly fit for a king.", 19, &[(1929, 1), (1933, 1)]),
        (19 | 20, 942) => ("The Master Chef gives you another bucket of water.", if player.count_item(2307) == 0 { 19 } else { 20 }, &[(1929, 1), (1933, 1)]),
        (27, 949) => ("Ah. Welcome, adventurer. I'm here to tell you all about quests. Lets start by opening the Quest List.", 27, &[]),
        (28, 949) => ("When you start a quest it will change colour to yellow, and to green when you've finished. This is so you can easily see what's complete, what's started and what's left to begin.", 29, &[]),
        (30, 948) => ("Hi there. You must be new around here. So what do I call you? 'Newcomer' seems so impersonal, and if we're going to be working together, I'd rather tell you by name.", 31, &[]),
        (34, 948) => ("So now you know what ore is in the rocks over there, why don't you have a go at mining some tin and copper? Here, you'll need this to start with.", 35, &[(1265, 1)]),
        (35..=38, 948) => ("You'll need a pickaxe to mine the rocks.", step, &[(1265, 1)]),
        (40, 948) => ("Okay, I'll show you how to make a dagger out of it. You'll be needing this.", 41, &[(2347, 1)]),
        (41 | 42, 948) => ("To start the process, use the bar on one of the anvils.", step, &[(2347, 1)]),
        (44, 944) => ("I'm Vannaka, the greatest swordsman alive.", 45, &[]),
        (47, 944) => ("Very good, but that little butter knife isn't going to protect you much. Here, take these.", 48, &[(1277, 1), (1171, 1)]),
        (48..=53, 944) if step != 53 => ("You should wield the sword and shield.", step, &[(1277, 1), (1171, 1)]),
        (53, 944) => ("Let's try some ranged attacking, with this you can kill foes from a distance. Also, foes unable to reach you are as good as dead. You'll be able to attack the rats, without entering the pit.", 54, &[(841, 1), (882, 30)]),
        (54, 944) => ("You'll need a bow and arrows to attack from a distance.", step, &[(841, 1), (882, 10)]),
        (58, 947) => ("Well there are three basic ways of making money here: combat, quests, and trading. I will talk you through each of them very quickly.", 59, &[]),
        (60, 954) => ("Greetings! I'd just like to briefly go over two topics with you: Prayer, and Friend's.", 61, &[]),
        (62, 954) => ("Prayers have all sorts of wonderful benefits! From boosting defence and damage, to protecting you from outside damage, to saving items on death!", 63, &[]),
        (65, 954) => ("For your friend and ignore lists, it's quite simple really! Use your friend list to keep track of players who you like, and ignore those you don't!", 66, &[]),
        (67, 946) => ("Good day, newcomer. My name is Terrova. I'm here to tell you about Magic. Let's start by opening your spell list.", 68, &[]),
        (69, 946) => ("Good. This is a list of your spells. Currently you can only cast one offensive spell called Wind Strike. Let's try it out on one of those chickens.", 70, &[(556, 15), (558, 15)]),
        (70, 946) => ("Here are some more runes. Try Wind Strike on a chicken.", 70, &[(556, 5), (558, 5)]),
        _ => return None,
    })
}

impl WorldState {
    /// Seed interaction targets from the scene, with the original NPC spawns
    /// already shipped in npc_spawns.json. Do not replace the map with actors
    /// or objects fabricated at hard-coded coordinates.
    pub(crate) fn enable_tutorial(&mut self) {
        if self.tutorial_enabled {
            return;
        }
        let Some(map) = self.terrain.as_mut() else {
            return;
        };
        let Ok(Some(_)) = map.locs_chunk_public(48, 48) else {
            return;
        };
        for &(rx, ry) in ISLAND {
            map.ensure_chunk(rx, ry);
            let Ok(Some(locs)) = map.locs_chunk_public(rx, ry) else {
                continue;
            };
            for loc in locs {
                let tile = Position {
                    x: (rx * 64 + i32::from(loc.x)) as u16,
                    y: (ry * 64 + i32::from(loc.y)) as u16,
                    plane: loc.plane,
                };
                if is_object(tile, loc.obj_id)
                    && !self
                        .objects
                        .iter()
                        .any(|o| o.obj_id == loc.obj_id && o.position == tile)
                {
                    self.objects.push(LiveObject {
                        obj_id: loc.obj_id,
                        position: tile,
                        respawn_at: None,
                        restore_id: None,
                    });
                }
            }
        }
        let mut index = self.npcs.iter().map(|npc| npc.index).max().unwrap_or(0);
        for spawn in crate::npcdata::spawns()
            .into_iter()
            .filter(|s| on_island(s.position))
        {
            let npc_id = spawn.npc_id;
            let position = spawn.position;
            if !matches!(npc_id, 41 | 86 | 494 | 495 | 952) && tutor_name(npc_id).is_none() {
                continue;
            }
            if self
                .npcs
                .iter()
                .any(|npc| npc.npc_id == npc_id && npc.position == position)
            {
                continue;
            }
            index += 1;
            self.npcs.push(LiveNpc {
                index,
                npc_id,
                spawn: position,
                position,
                wander_radius: 0,
                hp: super::npc_def(npc_id).max_hp,
                respawn_at: None,
                wander_cooldown: 0,
                target: None,
                poison_severity: 0,
                poison_ticks: 0,
                poison_owner: None,
            });
        }
        // Keep the original visible spot NPC; use the fishing engine at its tile.
        for npc in self
            .npcs
            .iter()
            .filter(|n| n.npc_id == 952 && on_island(n.position))
        {
            self.objects.push(LiveObject {
                obj_id: crate::skilling::OBJECT_FISHING_SPOT,
                position: npc.position,
                respawn_at: None,
                restore_id: None,
            });
        }
        self.tutorial_enabled = true;
    }

    pub fn finish_character_design(&mut self, username: &str, design: CharacterDesign) {
        let Some(player) = self.players.get_mut(username) else {
            return;
        };
        if player.tutorial_step != Some(0) || !design.valid() {
            return;
        }
        player.appearance.gender = design.gender;
        player.appearance.hair = i32::from(design.kit(0));
        player.appearance.torso = i32::from(design.kit(2));
        player.appearance.arms = i32::from(design.kit(3));
        player.appearance.legs = i32::from(design.kit(5));
        player.appearance.boots = i32::from(design.kit(6));
        player.appearance.kit_indices = Some(design.styles);
        player.appearance.body_colors = design.colors;
        player.appearance.one_button_mouse = design.one_button;
        self.set_tutorial_step(username, Some(1));
    }

    pub(crate) fn tutorial_input(&mut self, username: &str, input: packets::TutorialInput) {
        match input {
            packets::TutorialInput::Tab(id) => self.tutorial_event(username, Action::Tab(id)),
            packets::TutorialInput::Run => self.tutorial_event(username, Action::Run),
            packets::TutorialInput::Emote => self.tutorial_event(username, Action::Emote),
        }
    }

    pub(super) fn tutorial_event(&mut self, username: &str, action: Action) {
        let Some(p) = self.players.get(username) else {
            return;
        };
        let Some(step) = p.tutorial_step else {
            return;
        };
        if !on_island(p.position) {
            return;
        }
        if step == 48
            && matches!(action, Action::Wear(_))
            && ![1277, 1171]
                .iter()
                .all(|&id| p.equipment.iter().any(|i| i.id == id))
        {
            return;
        }
        if let Some(next) = advance(step, action) {
            self.set_tutorial_step(username, Some(next));
        }
    }

    pub(super) fn tutorial_talk(&mut self, username: &str, npc_id: u16, index: u16) -> bool {
        let Some(name) = tutor_name(npc_id) else {
            return false;
        };
        let Some(p) = self.players.get_mut(username) else {
            return false;
        };
        let Some(step) = p.tutorial_step else {
            return false;
        };
        let (line, options): (_, &[&str]) = match (step, npc_id) {
            (1..=70, 2796) if chebyshev(&p.position, &START) <= 8 => (
                "Hey, would you like to skip to the end? Choose wisely! This is the only time you get this choice.",
                &["Yes, I'd like to skip the tutorial.", "No, thanks."],
            ),
            (FINAL_STAGE, 946) => ("Well, you're all finished here now. I'll give you a reasonable number of starting items when you leave.", &["Yes, I'm ready.", "No, not yet."]),
            _ => (conversation(step, npc_id, p).map_or("Please follow the onscreen instructions!", |c| c.0), &["Continue"]),
        };
        p.dialogue = None;
        p.tutorial_talking = Some((index, step));
        self.send_to(
            username,
            &packets::encode_dialogue(&DialogueView {
                npc_index: index,
                name: name.into(),
                line: line.into(),
                options: options.iter().map(|s| (*s).into()).collect(),
            }),
        );
        true
    }

    pub(super) fn tutorial_choice(&mut self, username: &str, option: u8) -> bool {
        let Some(p) = self.players.get_mut(username) else {
            return false;
        };
        let Some((index, step)) = p.tutorial_talking.take() else {
            return false;
        };
        let npc = self
            .npcs
            .iter()
            .find(|n| {
                n.index == index
                    && n.position.plane == p.position.plane
                    && chebyshev(&n.position, &p.position) <= 3
            })
            .map(|n| n.npc_id);
        let mut next = None;
        let mut move_to = None;
        let mut finished = false;
        if option == 0 && p.tutorial_step == Some(step) {
            match npc {
                Some(2796) if (1..=70).contains(&step) && chebyshev(&p.position, &START) <= 8 => {
                    move_to = Some(SKIP_DESTINATION);
                    next = Some(FINAL_STAGE);
                }
                Some(946) if step == FINAL_STAGE => {
                    p.inventory.clear();
                    p.equipment.clear();
                    p.bank.clear();
                    // TutorialMagicTutorDialogue.kt STARTER_PACK / STARTER_BANK.
                    for (id, amount) in [
                        (1351, 1),
                        (590, 1),
                        (303, 1),
                        (315, 1),
                        (1925, 1),
                        (1931, 1),
                        (2309, 1),
                        (1265, 1),
                        (1205, 1),
                        (1277, 1),
                        (1171, 1),
                        (841, 1),
                        (882, 25),
                        (556, 25),
                        (558, 15),
                        (555, 6),
                        (557, 4),
                        (559, 2),
                    ] {
                        p.inventory.push(ItemStack { id, amount });
                    }
                    p.bank.push(ItemStack {
                        id: 995,
                        amount: 25,
                    });
                    p.spell = u8::MAX;
                    move_to = Some(MAINLAND);
                    finished = true;
                }
                Some(npc) => {
                    if let Some((_, stage, items)) = conversation(step, npc, p) {
                        for &(id, n) in items {
                            if p.count_item(id) == 0 && !p.equipment.iter().any(|i| i.id == id) {
                                let _ = p.add_item(id, n);
                            }
                        }
                        next = Some(stage);
                    }
                }
                None => {}
            }
        }
        if let Some(tile) = move_to {
            self.tutorial_move(username, tile);
        }
        if finished {
            self.set_tutorial_step(username, None);
        } else if let Some(next) = next {
            self.set_tutorial_step(username, Some(next));
        }
        self.send_item_panels(username);
        if finished {
            self.message(username, "Welcome to Lumbridge! To get more help, simply click on the Lumbridge Guide or one of the Tutors.");
        }
        self.close_tutorial_dialogue(username);
        true
    }

    pub(super) fn tutorial_object(&mut self, name: &str, id: u16, tile: Position) -> bool {
        let Some(p) = self.players.get(name) else {
            return false;
        };
        let Some(step) = p.tutorial_step else {
            return false;
        };
        if !on_island(tile)
            || tile.plane != p.position.plane
            || (!is_object(tile, id) && id != crate::skilling::OBJECT_FISHING_SPOT)
        {
            return false;
        }
        if matches!(
            id,
            3033..=3036 | 3042 | 3043 | crate::skilling::OBJECT_FISHING_SPOT
        ) && !matches!((step, id), (31, 3043) | (33, 3042))
        {
            return false;
        } // normal gathering
        if chebyshev(&p.position, &tile) > 2 {
            self.message(name, "You need to get closer to do that.");
            return true;
        }
        if is_door(id) {
            let allowed = match id {
                3014 => 3,
                3015 | 3016 => 16,
                3017 => 17,
                3018 => 22,
                3019 => 26,
                3020 | 3021 => 43,
                3022 | 3023 => 50,
                3024 => 57,
                3025 => 59,
                3026 => 66,
                _ => unreachable!(),
            };
            if step >= allowed && self.toggle_door(name, tile.x, tile.y, tile.plane) {
                self.tutorial_event(name, Action::Scenery(id));
            }
            return true;
        }
        match id {
            3029 if step >= 29 => self.tutorial_move(name, pos(tile.x, tile.y + 6400)),
            3028 if step >= 30 => self.tutorial_move(name, pos(tile.x, tile.y - 6400)),
            3030 if step >= 55 => self.tutorial_move(name, pos(tile.x, tile.y - 6400)),
            3031 if step >= 56 => self.tutorial_move(name, pos(tile.x, tile.y + 6400)),
            3028..=3031 => return true,
            3043 | 3042 => self.message(
                name,
                if id == 3043 {
                    "This rock contains tin."
                } else {
                    "This rock contains copper."
                },
            ),
            3045 if step >= 56 => {
                self.send_bank_panel(name);
                self.send_to(name, &[packets::OPCODE_OPEN_BANK]);
                self.tutorial_event(name, Action::Bank);
                return true;
            }
            3039 if step == 20 && p.count_item(2307) > 0 => {
                let p = self.players.get_mut(name).unwrap();
                super::remove_items(p, 2307, 1);
                let _ = p.add_item(2309, 1);
                self.message(name, "You bake a loaf of bread.");
                self.send_item_panels(name);
            }
            3044 if step == 38 && p.count_item(436) > 0 && p.count_item(438) > 0 => {
                let p = self.players.get_mut(name).unwrap();
                super::remove_items(p, 436, 1);
                super::remove_items(p, 438, 1);
                let _ = p.add_item(2349, 1);
                self.award_xp(name, packets::skill_id::SMITHING, 6.2);
                self.send_item_panels(name);
                self.tutorial_event(name, Action::Gather(2349));
                return true;
            }
            2783 if matches!(step, 41 | 42) && p.count_item(2349) > 0 && p.count_item(2347) > 0 => {
                self.tutorial_event(name, Action::Scenery(id));
                self.send_to(
                    name,
                    &packets::encode_dialogue(&DialogueView {
                        npc_index: 0,
                        name: "Smithing".into(),
                        line: "What would you like to make?".into(),
                        options: vec!["Bronze dagger".into(), "Cancel".into()],
                    }),
                );
                self.players.get_mut(name).unwrap().tutorial_smithing = true;
                return true;
            }
            _ => return true,
        }
        self.tutorial_event(name, Action::Scenery(id));
        true
    }

    pub(super) fn tutorial_smith_choice(&mut self, name: &str, option: u8) -> bool {
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        if !std::mem::take(&mut p.tutorial_smithing) {
            return false;
        }
        if option != 0 || p.tutorial_step != Some(42) {
            self.close_tutorial_dialogue(name);
            return true;
        }
        if let Some(msg) = super::smith_backpack(p) {
            self.message(name, &msg);
            self.send_item_panels(name);
            if self.players[name].count_item(1205) != 0 {
                self.award_xp(name, packets::skill_id::SMITHING, 12.5);
                self.tutorial_event(name, Action::Gather(1205));
            }
        }
        self.close_tutorial_dialogue(name);
        true
    }

    fn close_tutorial_dialogue(&self, name: &str) {
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: 0,
                name: String::new(),
                line: String::new(),
                options: Vec::new(),
            }),
        );
    }

    fn tutorial_move(&mut self, username: &str, tile: Position) {
        let Some(p) = self.players.get_mut(username) else {
            return;
        };
        p.position = tile;
        p.cancel_route();
        p.combat_target = None;
        p.skill_action = None;
        if let Some(map) = &mut self.terrain {
            map.ensure_chunk(i32::from(tile.x / 64), i32::from(tile.y / 64));
        }
        self.send_to(
            username,
            &packets::encode_region(tile.x, tile.y, tile.plane),
        );
        self.send_to(username, &self.npc_list_frame_for(tile));
    }

    pub(crate) fn visible_design(player: &Player) -> Option<CharacterDesign> {
        let a = &player.appearance;
        a.kit_indices
            .map(|styles| CharacterDesign {
                one_button: a.one_button_mouse,
                gender: a.gender,
                styles,
                colors: a.body_colors,
            })
            .filter(|design| design.valid())
    }

    pub(crate) fn intro_frame(player: &Player) -> Vec<u8> {
        packets::encode_intro(player.tutorial_step, Self::visible_design(player))
    }

    fn set_tutorial_step(&mut self, username: &str, step: Option<u8>) {
        let Some(p) = self.players.get_mut(username) else {
            return;
        };
        p.tutorial_step = step;
        let frame = Self::intro_frame(p);
        self.send_to(username, &frame);
        if let Err(err) = self.save_player(username) {
            tracing::warn!(%err, username, "could not save tutorial progress");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_config::WorldProps;
    use rs2009_db::Db;

    #[test]
    fn new_account_uses_original_spawn_levels_and_design_survives_relogin() {
        let mut world = WorldState::new(WorldProps::default(), Db::open_in_memory().unwrap());
        world.tutorial_enabled = true; // use the native engine without external assets
        world.login_player("novice", "pass").unwrap();
        let p = &world.players["novice"];
        assert_eq!(p.position, START);
        assert_eq!(p.tutorial_step, Some(0));
        assert!(p.inventory.is_empty());
        for (skill, level) in p.skills.levels().iter().enumerate() {
            assert_eq!(
                *level,
                if skill == packets::skill_id::HITPOINTS {
                    10
                } else {
                    1
                }
            );
        }
        let design = CharacterDesign {
            one_button: true,
            gender: 1,
            styles: [2, 0, 1, 0, 0, 3, 0],
            colors: [0; 5],
        };
        world.finish_character_design("novice", design);
        world.tutorial_input("novice", packets::TutorialInput::Tab(tab::INVENTORY));
        assert_eq!(world.players["novice"].tutorial_step, Some(1));
        world.tutorial_input("novice", packets::TutorialInput::Tab(tab::OPTIONS));
        let guide = world.npcs.iter().find(|n| n.npc_id == 945).unwrap().index;
        assert!(world.talk_to("novice", guide));
        world.dialogue_choice("novice", 0);
        assert_eq!(world.players["novice"].position, START);
        world.logout_player("novice").unwrap();
        world.login_player("novice", "pass").unwrap();
        let frame = WorldState::intro_frame(&world.players["novice"]);
        assert_eq!(
            packets::decode_intro(&frame[1..]).unwrap(),
            (Some(3), Some(design))
        );
    }

    #[test]
    fn lessons_and_skip_both_graduate_once_and_persist() {
        use Action::*;
        for skip in [false, true] {
            let mut world = WorldState::new(WorldProps::default(), Db::open_in_memory().unwrap());
            world.tutorial_enabled = true;
            world.login_player("newbie", "pw").unwrap();
            world.finish_character_design("newbie", CharacterDesign::default());
            world.chat("newbie", "::home");
            assert_eq!(world.players["newbie"].position, START);
            if skip {
                talk(&mut world, 2796);
                assert_eq!(world.players["newbie"].position, SKIP_DESTINATION);
            } else {
                // Replay skill and scenery events. Use actual NPC spawns, dialogue
                // choices, handouts and equipment checks for the lessons.
                while let Some(step) = world.players["newbie"].tutorial_step {
                    if step == FINAL_STAGE {
                        break;
                    }
                    let instructor = match step {
                        2 => 945,
                        4 | 11 => 943,
                        18 => 942,
                        28 => 949,
                        30 | 34 | 40 => 948,
                        44 | 47 | 53 => 944,
                        58 => 947,
                        60 | 62 | 65 => 954,
                        67 | 69 => 946,
                        _ => 0,
                    };
                    if instructor != 0 {
                        talk(&mut world, instructor);
                        continue;
                    }
                    let action = match step {
                        3 => Scenery(3014),
                        6 => Scenery(3033),
                        7 => Gather(1511),
                        8 => FinishingFire,
                        12 => Scenery(952),
                        13 => Gather(317),
                        14 => CookShrimp(false),
                        15 => CookShrimp(true),
                        16 => Scenery(3015),
                        17 => Scenery(3017),
                        19 => Dough,
                        20 => Scenery(3039),
                        22 => Scenery(3018),
                        24 => Emote,
                        25 => Run,
                        26 => Scenery(3019),
                        29 => Scenery(3029),
                        31 | 35 => Scenery(3043),
                        33 => Scenery(3042),
                        36 => Gather(438),
                        37 => Gather(436),
                        38 => Gather(2349),
                        41 => Scenery(2783),
                        42 => Gather(1205),
                        43 => Scenery(3020),
                        46 => Wear(1205),
                        48 => {
                            for id in [1277, 1171] {
                                let slot = world.players["newbie"]
                                    .inventory
                                    .iter()
                                    .position(|i| i.id == id)
                                    .unwrap();
                                assert!(world.equip_item("newbie", slot as u8));
                            }
                            assert_eq!(world.players["newbie"].tutorial_step, Some(49));
                            continue;
                        }
                        50 => Scenery(3022),
                        51 => Scenery(86),
                        52 => Kill(86, Combat::Melee),
                        54 => Kill(86, Combat::Ranged),
                        55 => Scenery(3030),
                        56 => Bank,
                        57 => Scenery(3024),
                        59 => Scenery(3025),
                        66 => Scenery(3026),
                        70 => Kill(41, Combat::Magic),
                        _ => Tab(rs2009_protocol::tutorial::flashing_tab(step)
                            .expect("missing tutorial objective")),
                    };
                    world.tutorial_event("newbie", action);
                    assert!(
                        world.players["newbie"].tutorial_step.unwrap() > step,
                        "stuck at {step}"
                    );
                }
            }
            assert_eq!(world.players["newbie"].tutorial_step, Some(FINAL_STAGE));
            talk(&mut world, 946);
            world.logout_player("newbie").unwrap();
            world.login_player("newbie", "pw").unwrap();
            let player = &world.players["newbie"];
            assert_eq!(player.tutorial_step, None);
            assert_eq!(player.position, MAINLAND);
            assert_eq!(player.count_item(882), 25);
            assert_eq!(player.count_item(1351), 1);
            assert_eq!(
                player.bank,
                vec![ItemStack {
                    id: 995,
                    amount: 25
                }]
            );
        }
    }

    fn talk(world: &mut WorldState, id: u16) {
        let npc = world
            .npcs
            .iter()
            .find(|n| n.npc_id == id && on_island(n.position))
            .unwrap();
        let index = npc.index;
        world.players.get_mut("newbie").unwrap().position = npc.position;
        assert!(world.talk_to("newbie", index));
        let prior = world.players["newbie"].tutorial_step;
        world.dialogue_choice("newbie", 0);
        assert_ne!(
            world.players["newbie"].tutorial_step, prior,
            "stalled at NPC {id}"
        );
    }

    #[test]
    fn gate_checks_specific_action_and_correct_object_or_item() {
        assert_eq!(advance(3, Action::Scenery(3014)), Some(4));
        assert_eq!(advance(3, Action::Scenery(3017)), None);
        assert_eq!(advance(20, Action::Gather(315)), None);
        assert_eq!(advance(35, Action::Scenery(3042)), None);
        assert_eq!(advance(36, Action::Gather(438)), Some(37));
        assert_eq!(advance(52, Action::Kill(86, Combat::Ranged)), None);
        assert_eq!(
            advance(70, Action::Kill(41, Combat::Magic)),
            Some(FINAL_STAGE)
        );
    }
}

#[cfg(test)]
mod native_cache_tests {
    use super::*;

    #[test]
    #[ignore = "needs the 530 cache packaged by the release workflow"]
    fn real_cache_native_tutorial_scene() {
        let dir = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let props = rs2009_config::WorldProps::default();
        let db = rs2009_db::Db::open_in_memory().unwrap();
        let mut world = WorldState::new(props, db);
        world.terrain = crate::movement::TerrainMap::open(std::path::Path::new(&dir));
        world.enable_tutorial();
        assert!(
            world.tutorial_enabled,
            "the original island region should open"
        );
        world.login_player("novice", "pass").unwrap();
        assert_eq!(world.players["novice"].position, START);
        assert_eq!(world.players["novice"].tutorial_step, Some(0));
        let door = world
            .objects
            .iter()
            .find(|o| o.obj_id == 3014 && o.position.plane == 0)
            .unwrap()
            .position;
        let map = world.terrain.as_mut().unwrap();
        let loc = map.loc_at(door.x, door.y, door.plane, 3014).unwrap();
        let (dx, dy) = [(-1, 0), (0, 1), (1, 0), (0, -1)][usize::from(loc.rotation)];
        let other = pos(
            (i32::from(door.x) + dx) as u16,
            (i32::from(door.y) + dy) as u16,
        );
        eprintln!("Tutorial door {loc:?} between {door:?} and {other:?}");
        assert!(!crate::movement::step_allowed(map, door, other));
        assert!(!crate::movement::step_allowed(map, other, door));
        map.set_loc_wall(door.x, door.y, 0, loc.loc_type, loc.rotation, false);
        assert!(crate::movement::step_allowed(map, door, other));
        assert!(crate::movement::step_allowed(map, other, door));
        assert!(crate::movement::find_path(map, START, door, 4000).is_some());
        map.set_loc_wall(door.x, door.y, 0, loc.loc_type, loc.rotation, true);
        assert!(!crate::movement::step_allowed(map, door, other));
        world.players.get_mut("novice").unwrap().tutorial_step = Some(3);
        assert!(world.object_action("novice", door.x, door.y));
        for _ in 0..6 {
            world.step_tick();
        }
        assert_eq!(world.players["novice"].position, other);
        assert_eq!(world.players["novice"].tutorial_step, Some(4));
        assert!(world.set_walk_target("novice", door.x, door.y, false));
        world.step_tick();
        assert_eq!(world.players["novice"].position, door);
        for id in [
            3014, 3015, 3017, 3019, 3024, 3029, 3030, 3039, 3042, 3043, 3044, 3045, 2783,
        ] {
            assert!(
                world
                    .objects
                    .iter()
                    .any(|o| o.obj_id == id && on_island(o.position)),
                "missing island scenery {id}"
            );
        }
    }
}
