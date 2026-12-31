//! Achievement diaries. Only successful world actions reach this module.
//! Tier id = 4 * region id + difficulty. Each tier owns two consecutive
//! task ids. These ids are save keys, so keep the order within each region.
use super::{Player, Position, WorldState};
use crate::quests::{quest_id as q, STAGE_COMPLETE};
use rs2009_protocol::{
    diary::{self, Area, Tier, TIERS},
    packets::skill_id::*,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Event {
    Walk(Position),
    Bury,
    Fire,
    Cook,
    Carve(u16),
    Cast(&'static str),
    Travel(&'static str),
    Quest(u8),
}
use Event::*;

type Task = (&'static str, Event);
struct Region {
    id: u8,
    name: &'static str,
    /// Centre and radius for local activities on the surface.
    bounds: (u16, u16, u16),
    skill: usize,
    gear: [Option<u16>; 3],
    lamps: [u16; 3],
    tasks: [[Task; 2]; 4],
}

const fn visit(x: u16, y: u16) -> Event {
    Walk(Position { x, y, plane: 0 })
}
const HEAD_START: [u32; 4] = [100, 500, 1_000, 2_500];
const ELITE_LAMP: u16 = 13227;

#[rustfmt::skip]
const REGIONS: &[Region] = &[
    Region {
        id: 0, name: "Lumbridge", bounds: (3222,3218,45), skill: COOKING,
        gear: [Some(13560), Some(13561), Some(13562)], lamps: [11185,11186,11187],
        tasks: [
            [("Light a log fire", Fire), ("Bury bones", Bury)],
            [("Cook food without burning it", Cook), ("Finish Cook's Assistant", Quest(q::COOKS_ASSISTANT))],
            [("Teleport to Lumbridge by spell", Cast("Lumbridge")), ("Carve an oak shortbow", Carve(54))],
            [("Cast High Alchemy", Cast("High Alchemy")), ("Finish Rune Mysteries", Quest(q::RUNE_MYSTERIES))],
        ],
    },
    Region {
        id: 1, name: "Karamja", bounds: (2855,3120,125), skill: FISHING,
        gear: [Some(11136),Some(11138),Some(11140)], lamps: [11137,11139,11141],
        tasks: [
            [("Travel to Karamja", Travel("Karamja")), ("Walk to Musa Point dock (2954,3147)", visit(2954,3147))],
            [("Travel to Brimhaven", Travel("Brimhaven")), ("Cook food without burning it", Cook)],
            [("Cast Superheat", Cast("Superheat")), ("Finish Pirate's Treasure", Quest(q::PIRATES_TREASURE))],
            [("Cast High Alchemy", Cast("High Alchemy")), ("Walk to Shilo Village (2852,2955)", visit(2852,2955))],
        ],
    },
    Region {
        id: 2, name: "Fremennik", bounds: (2658,3680,82), skill: AGILITY,
        gear: [Some(14571),Some(14572),Some(14573)], lamps: [14574,14575,14576],
        tasks: [
            [("Walk to Rellekka docks (2621,3687)", visit(2621,3687)), ("Light a log fire", Fire)],
            [("Cook food without burning it", Cook), ("Carve a longbow", Carve(48))],
            [("Carve an oak longbow", Carve(56)), ("Cast Superheat", Cast("Superheat"))],
            [("Cast High Alchemy", Cast("High Alchemy")), ("Walk to the lighthouse (2510,3640)", visit(2510,3640))],
        ],
    },
    Region {
        id: 3, name: "Varrock", bounds: (3213,3424,70), skill: MAGIC,
        gear: [Some(11756),Some(11757),Some(11758)], lamps: [11753,11754,11755],
        tasks: [
            [("Walk to the fountain (3213,3424)", visit(3213,3424)), ("Walk to the Exchange (3165,3485)", visit(3165,3485))],
            [("Finish Romeo & Juliet", Quest(q::ROMEO_AND_JULIET)), ("Cast Low Alchemy", Cast("Low Alchemy"))],
            [("Teleport to Varrock by spell", Cast("Varrock")), ("Finish Demon Slayer", Quest(q::DEMON_SLAYER))],
            [("Cast High Alchemy", Cast("High Alchemy")), ("Finish Shield of Arrav", Quest(q::SHIELD_OF_ARRAV))],
        ],
    },
    Region {
        id: 4, name: "Falador", bounds: (2965,3378,58), skill: MINING,
        gear: [Some(14577),Some(14578),Some(14579)], lamps: [14580,14581,14582],
        tasks: [
            [("Walk to the park (3000,3376)", visit(3000,3376)), ("Bury bones", Bury)],
            [("Finish Doric's Quest", Quest(q::DORICS_QUEST)), ("Carve a wooden stock", Carve(9440))],
            [("Teleport to Falador by spell", Cast("Falador")), ("Finish The Knight's Sword", Quest(q::THE_KNIGHTS_SWORD))],
            [("Cast Superheat", Cast("Superheat")), ("Finish Black Knights' Fortress", Quest(q::BLACK_KNIGHTS_FORTRESS))],
        ],
    },
    Region {
        id: 5, name: "Seers' Village", bounds: (2724,3488,50), skill: FLETCHING,
        gear: [Some(14631),None,Some(14632)], lamps: [14633,14634,14635],
        tasks: [
            [("Walk to the bank (2725,3492)", visit(2725,3492)), ("Carve arrow shafts", Carve(52))],
            [("Carve a shortbow", Carve(50)), ("Light a log fire", Fire)],
            [("Teleport to Camelot by spell", Cast("Camelot")), ("Carve an oak stock", Carve(9442))],
            [("Cast High Alchemy", Cast("High Alchemy")), ("Travel to Catherby", Travel("Catherby"))],
        ],
    },
];

fn near(pos: Position, (x, y, r): (u16, u16, u16)) -> bool {
    pos.plane == 0 && pos.x.abs_diff(x) <= r && pos.y.abs_diff(y) <= r
}

impl Region {
    fn tier_id(&self, tier: usize) -> u8 {
        self.id * 4 + tier as u8
    }

    fn matches(&self, required: Event, action: Event, pos: Position) -> bool {
        match (required, action) {
            (Walk(goal), Walk(step)) => near(step, (goal.x, goal.y, 8)),
            (Quest(_), _) | (Travel(_), _) => required == action,
            _ => required == action && near(pos, self.bounds),
        }
    }

    fn done(&self, p: &Player, tier: usize, index: usize) -> bool {
        let task_id = self.tier_id(tier) * 2 + index as u8;
        p.diaries.tasks.contains(&task_id)
            || matches!(self.tasks[tier][index].1, Quest(id) if p.quests.get(&id)==Some(&STAGE_COMPLETE))
    }

    fn complete(&self, p: &Player, tier: usize) -> bool {
        (0..2).all(|i| self.done(p, tier, i))
    }

    fn rewards(&self, tier: usize) -> (Option<u16>, u16) {
        (
            self.gear.get(tier).copied().flatten(),
            self.lamps.get(tier).copied().unwrap_or(ELITE_LAMP),
        )
    }
}

impl Player {
    /// Completion is independent of claiming the rewards or retaining the gear.
    pub fn all_diaries_complete(&self) -> bool {
        REGIONS
            .iter()
            .all(|region| (0..4).all(|tier| region.complete(self, tier)))
    }
}

impl WorldState {
    pub(super) fn diary_event(&mut self, user: &str, action: Event) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if p.tutorial_step.is_some() {
            return;
        }
        let mut messages = Vec::new();
        for region in REGIONS {
            for (tier, tasks) in region.tasks.iter().enumerate() {
                for (idx, &(description, trigger)) in tasks.iter().enumerate() {
                    if region.matches(trigger, action, p.position)
                        && p.diaries.tasks.insert(region.tier_id(tier) * 2 + idx as u8)
                    {
                        let status = if region.complete(p, tier) {
                            "tier complete"
                        } else {
                            "task complete"
                        };
                        messages.push(format!(
                            "{} {} {status}: {description}.",
                            region.name, TIERS[tier]
                        ));
                    }
                }
            }
        }
        if !messages.is_empty() {
            for message in messages {
                self.message(user, &message);
            }
            self.send_diaries(user);
        }
    }

    pub(crate) fn send_diaries(&self, user: &str) {
        let Some(p) = self.players.get(user) else {
            return;
        };
        let areas: Vec<_> = REGIONS
            .iter()
            .map(|r| Area {
                name: r.name.into(),
                tiers: std::array::from_fn(|tier| {
                    let id = r.tier_id(tier);
                    let (gear, lamp) = r.rewards(tier);
                    let lamp = crate::lamps::lamp_for(lamp).expect("diary lamp");
                    let gear = gear
                        .map(|id| format!("{} + ", self.item_defs.name(id)))
                        .unwrap_or_default();
                    Tier {
                        id,
                        tasks: std::array::from_fn(|i| {
                            (r.tasks[tier][i].0.into(), r.done(p, tier, i))
                        }),
                        claimed: p.diaries.claimed.contains(&id),
                        reward: format!(
                            "{gear}{} XP lamp + {} {} XP",
                            lamp.xp,
                            HEAD_START[tier],
                            crate::SKILL_NAMES[r.skill]
                        ),
                    }
                }),
            })
            .collect();
        self.send_to(user, &diary::journal(&areas));
    }

    pub(crate) fn claim_diary(&mut self, user: &str, id: u8) {
        let Some(region) = REGIONS.iter().find(|r| r.id == id / 4) else {
            return;
        };
        let tier = usize::from(id % 4);
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        let (gear, lamp) = region.rewards(tier);
        let slots = 1 + usize::from(gear.is_some());
        if p.tutorial_step.is_some() || p.diaries.claimed.contains(&id) {
            return;
        }
        if !region.complete(p, tier)
            || (0..tier).any(|t| !p.diaries.claimed.contains(&region.tier_id(t)))
        {
            self.message(
                user,
                "Complete both tasks and claim earlier tiers in this region first.",
            );
            return;
        }
        // Gear and lamps are non-stackable. Reserve the entire reward before
        // granting items, marking the claim, or awarding head-start XP.
        if p.inventory.len() + slots > Player::INVENTORY_CAPACITY {
            self.message(
                user,
                &format!("You need {slots} free inventory slot(s) to claim this reward."),
            );
            return;
        }
        if let Some(item) = gear {
            p.add_item(item, 1);
        }
        p.add_item(lamp, 1);
        p.diaries.claimed.insert(id);
        self.award_xp(user, region.skill, HEAD_START[tier] as f64);
        self.message(
            user,
            &format!(
                "You claimed the {} {} diary reward. Rub the lamp to choose a skill.",
                region.name, TIERS[tier]
            ),
        );
        self.send_item_panels(user);
        self.send_diaries(user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::{
        saves::{ItemStack, PlayerSave},
        Db,
    };
    use rs2009_protocol::packets::item_action;
    const USER: &str = "diarist";
    fn world() -> WorldState {
        let mut w = WorldState::new(Default::default(), Db::open_in_memory().unwrap());
        w.props.default_xp_rate = 1.;
        w.login_player(USER, "pw").unwrap();
        w
    }
    fn act(w: &mut WorldState, item: u16, action: u8) {
        let slot = w.players[USER]
            .inventory
            .iter()
            .position(|s| s.id == item)
            .unwrap();
        assert!(w.item_action(USER, slot as u8, action));
    }
    fn relog(w: &mut WorldState) {
        assert!(w.logout_player(USER).unwrap());
        w.login_player(USER, "pw").unwrap();
    }
    #[test]
    fn fire_and_burial_award_wearable_ring_and_usable_lamp_once_across_relog() {
        let mut w = world();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        w.attach_session(USER, tx);
        w.players.get_mut(USER).unwrap().add_item(1511, 1);
        act(&mut w, 1511, item_action::LIGHT);
        let snapshot = std::iter::from_fn(|| rx.try_recv().ok())
            .find(|f| f[0] == diary::JOURNAL)
            .unwrap();
        let areas: Vec<Area> = serde_json::from_slice(&snapshot[1..]).unwrap();
        assert_eq!(areas.len(), 6);
        assert!(areas[0].tiers[0].tasks[0].1);
        assert!(!areas[0].tiers[0].complete());
        w.claim_diary(USER, 0);
        assert_eq!(w.players[USER].count_item(13560), 0);
        relog(&mut w);
        w.players.get_mut(USER).unwrap().add_item(526, 1);
        act(&mut w, 526, item_action::BURY);
        let xp = w.players[USER].skills.xp[COOKING];
        w.claim_diary(USER, 0);
        assert_eq!(w.players[USER].skills.xp[COOKING], xp + 100);
        act(&mut w, 13560, item_action::EQUIP);
        assert!(w.players[USER].equipment.iter().any(|s| s.id == 13560));
        let attack = w.players[USER].skills.xp[ATTACK];
        act(&mut w, 11185, item_action::RUB);
        w.dialogue_choice(USER, 0);
        w.dialogue_choice(USER, 0);
        assert_eq!(w.players[USER].skills.xp[ATTACK], attack + 500);
        relog(&mut w);
        w.claim_diary(USER, 0);
        let p = &w.players[USER];
        assert_eq!(p.count_item(13560), 1);
        assert_eq!(p.count_item(11185), 0);
        assert_eq!(p.skills.xp[COOKING], xp + 100);
        assert!(p.diaries.claimed.contains(&0));
        assert!(!p.all_diaries_complete());
    }
    #[test]
    fn range_quest_spell_and_carving_require_success_before_giving_credit() {
        let mut w = world();
        let p = w.players.get_mut(USER).unwrap();
        p.position = Position {
            x: 3209,
            y: 3219,
            plane: 0,
        };
        p.inventory.clear();
        for skill in [COOKING, MAGIC, FLETCHING] {
            p.skills.add_xp(skill, 100_000., 1.);
        }
        assert!(w.object_action(USER, 3208, 3219));
        w.complete_quest(USER, q::COOKS_ASSISTANT);
        w.cast(USER, "Lumbridge");
        assert!(w.players[USER].diaries.tasks.is_empty());

        let p = w.players.get_mut(USER).unwrap();
        for item in [946, 1521, 317, 1944, 1927, 1933, 557, 563] {
            p.add_item(item, 1);
        }
        p.add_item(556, 3);
        assert!(w.object_action(USER, 3208, 3219));
        w.complete_quest(USER, q::COOKS_ASSISTANT);
        w.cast(USER, "Lumbridge");
        assert!(w.use_item_on_item(USER, 0, 1));
        w.dialogue_choice(USER, 0);
        assert_eq!(
            w.players[USER]
                .diaries
                .tasks
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            [2, 3, 4, 5]
        );
    }

    #[test]
    fn invalid_out_of_order_and_full_pack_claims_cannot_partially_grant() {
        let mut w = world();
        let p = w.players.get_mut(USER).unwrap();
        p.diaries.tasks.extend(0..48);
        assert!(p.all_diaries_complete());
        p.inventory.resize(
            27,
            ItemStack {
                id: 1205,
                amount: 1,
            },
        );
        let xp = p.skills.xp;
        for id in [255, 1, 0] {
            w.claim_diary(USER, id);
        }
        let p = w.players.get_mut(USER).unwrap();
        assert_eq!(p.inventory.len(), 27);
        assert!(p.diaries.claimed.is_empty());
        assert_eq!(p.skills.xp, xp);
        p.inventory.clear();
        w.claim_diary(USER, 1);
        assert!(w.players[USER].diaries.claimed.is_empty());
        for id in 0..24 {
            w.players.get_mut(USER).unwrap().inventory.clear();
            w.claim_diary(USER, id);
            let p = &w.players[USER];
            assert!(p.diaries.claimed.contains(&id));
            let (gear, lamp) = REGIONS[(id / 4) as usize].rewards((id % 4) as usize);
            assert!(crate::lamps::lamp_for(lamp).is_some());
            assert_eq!(p.count_item(lamp), 1);
            if let Some(item) = gear {
                assert_eq!(p.count_item(item), 1);
                assert!(w.item_defs.get(item).unwrap().equipable);
            }
        }
    }
    #[test]
    fn only_successful_local_actions_count_and_old_saves_keep_finished_quests() {
        let mut old = serde_json::to_value(PlayerSave::default()).unwrap();
        old.as_object_mut().unwrap().remove("diaries");
        let old: PlayerSave = serde_json::from_value(old).unwrap();
        assert_eq!(old.diaries, Default::default());
        let mut w = world();
        let p = w.players.get_mut(USER).unwrap();
        p.position = Position {
            x: 2622,
            y: 3687,
            plane: 0,
        };
        p.inventory.clear();
        p.add_item(1511, 1);
        act(&mut w, 1511, item_action::LIGHT);
        assert!(w.players[USER].diaries.tasks.is_empty());
        w.players.get_mut(USER).unwrap().add_item(590, 1);
        act(&mut w, 1511, item_action::LIGHT);
        assert!(w.set_walk_target(USER, 2621, 3687, false));
        w.step_tick();
        let p = w.players.get_mut(USER).unwrap();
        assert_eq!(
            p.diaries.tasks.iter().copied().collect::<Vec<_>>(),
            [16, 17]
        );
        p.quests.insert(q::COOKS_ASSISTANT, STAGE_COMPLETE);
        assert!(REGIONS[0].done(p, 1, 1));
        w.claim_diary(USER, 8);
        assert_eq!(w.players[USER].count_item(14571), 1);
    }
}
