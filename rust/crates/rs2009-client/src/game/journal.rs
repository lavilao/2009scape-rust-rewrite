//! Paged quest list and live objectives, keyed by quest ID across server updates.
use super::{
    item_name, Font, GameState, QuestView, Screen, BLACK, CYAN, GOLD, GRAY, GREEN, SKILLS, WHITE,
};
use rs2009_protocol::adventures::{self, Kind};
const TOP: i32 = 32;
const ROW: i32 = 20;
fn skill(id: usize) -> &'static str {
    SKILLS
        .iter()
        .find(|s| s.id == id)
        .map_or("Skill", |s| s.name)
}
fn status(stage: u8) -> (&'static str, u32) {
    match stage {
        0 => ("Not started", GRAY),
        100 => ("Complete", GREEN),
        _ => ("In progress", CYAN),
    }
}
fn items(stacks: &[(u16, u32)]) -> String {
    let mut totals: Vec<(u16, u32)> = Vec::new();
    for &(id, n) in stacks {
        if let Some(entry) = totals.iter_mut().find(|v| v.0 == id) {
            entry.1 += n;
        } else {
            totals.push((id, n))
        }
    }
    totals
        .into_iter()
        .map(|(id, n)| {
            if n == 1 {
                item_name(id).to_owned()
            } else {
                format!("{n} x {}", item_name(id))
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
impl GameState {
    pub(super) fn last_quest_page(&self) -> usize {
        self.quests.len().saturating_sub(1) / Self::QUEST_PANEL_ROWS * Self::QUEST_PANEL_ROWS
    }
    fn change_page(&mut self, up: bool) {
        let offset = self.quests_diary.offset;
        self.quests_diary.offset = if up {
            offset.saturating_sub(Self::QUEST_PANEL_ROWS)
        } else {
            (offset + Self::QUEST_PANEL_ROWS).min(self.last_quest_page())
        };
    }
    pub(crate) fn quest_scroll(&mut self, width: i32, mouse: (f32, f32), up: bool) -> bool {
        let (x, y, w, h) = Self::quest_rect(width);
        if !self.quest_open || !crate::app::hit_rect([x, y, w, h], mouse) {
            return false;
        }
        if !self.quests_diary.open && self.quests_diary.selection.is_none() {
            self.change_page(up);
        } else if !self.quests_diary.open && self.quests_diary.selection.is_some() {
            self.change_detail_page(up);
        }
        true
    }
    fn change_detail_page(&mut self, up: bool) {
        let last = self.quests_diary.detail_pages.get().saturating_sub(1);
        let current = self.quests_diary.detail_page.min(last);
        self.quests_diary.detail_page = if up {
            current.saturating_sub(1)
        } else {
            (current + 1).min(last)
        };
    }
    /// Paginate the actual font-wrapped lines so long paragraphs and late
    /// objectives are reachable without drawing over the footer or header.
    fn detail_layout(
        &self,
        view: &QuestView,
        font: &mut Font,
        width: i32,
        height: i32,
    ) -> Vec<Vec<(u32, i32, String)>> {
        let mut pages = vec![Vec::new()];
        let mut ry = 0;
        for (color, text) in self.notes(view) {
            let mut line = text.as_str();
            while !line.is_empty() {
                let fit = font.fit_prefix(13, false, line, width);
                let end = if fit.len() == line.len() {
                    fit.len()
                } else {
                    fit.rfind(' ').filter(|&n| n > 0).unwrap_or(fit.len())
                };
                if end == 0 {
                    break;
                }
                if ry + 16 > height {
                    pages.push(Vec::new());
                    ry = 0;
                }
                pages
                    .last_mut()
                    .unwrap()
                    .push((color, ry, line[..end].to_owned()));
                line = line[end..].trim_start();
                ry += 16;
            }
            ry += 7;
        }
        pages
    }
    pub(super) fn objective(&self) -> Option<&'static adventures::Step> {
        let id = self.quests_diary.selection?;
        let view = self.quests.iter().find(|q| q.quest == id)?;
        if id == adventures::curse_of_zaros::ID && view.stage != 100 {
            return Some(adventures::curse_of_zaros::objective(
                self.curse_of_zaros_view.path,
                self.curse_of_zaros_view.spoken,
            ));
        }
        if id == adventures::digsite::ID {
            let hand_in = match view.stage {
                6 => Some(681),
                11 => Some(699),
                _ => None,
            };
            if hand_in.is_some_and(|id| {
                self.inventory
                    .iter()
                    .any(|s| s.item_id == id && s.amount > 0)
            }) {
                return Some(&adventures::digsite::ACTORS[10].0);
            }
        }
        if id == adventures::digsite::ID && (3..=5).contains(&view.stage) {
            let flags = self.digsite_view.answers[(view.stage - 3) as usize];
            for (bit, actor) in [(1, 4), (2, 5), (4, 6)] {
                if flags & bit == 0 {
                    return Some(&adventures::digsite::ACTORS[actor].0);
                }
            }
            return Some(&adventures::digsite::ACTORS[0].0);
        }
        if id == adventures::rag_and_bone_man::ID {
            use adventures::rag_and_bone_man as r;
            if view.stage == 100 {
                return None;
            }
            if view.stage == 0 {
                return Some(&r::ACTORS[0].0);
            }
            let have = |id| {
                self.inventory
                    .iter()
                    .any(|s| s.item_id == id && s.amount > 0)
            };
            if self.rag_and_bone_man_view.submitted == 255
                || r::BONES.iter().enumerate().any(|(i, b)| {
                    self.rag_and_bone_man_view.submitted & (1 << i) == 0 && have(b.clean())
                })
            {
                return Some(&r::ACTORS[0].0);
            }
            if self.rag_and_bone_man_view.boiler > 0 || r::BONES.iter().any(|b| have(b.wet())) {
                return Some(&r::OBJECTS[0].0);
            }
            for (i, b) in r::BONES.iter().enumerate() {
                if self.rag_and_bone_man_view.submitted & (1 << i) == 0 {
                    return Some(if have(b.raw) {
                        &r::ACTORS[1].0
                    } else {
                        &r::MONSTERS[i]
                    });
                }
            }
        }
        let step = if id == adventures::tribal_totem::ID {
            match view.stage {
                0 => 0,
                10 => 1,
                20 => 3,
                25 => 4,
                30 if !self.tribal_totem_view.door_unlocked => 5,
                30 if !self.tribal_totem_view.stairs_checked => 6,
                30 => 7,
                35 => 8,
                _ => return None,
            }
        } else {
            view.stage as usize
        };
        adventures::find(id)?.steps.get(step)
    }
    pub(super) fn quest_press(&mut self, dx: i32, dy: i32) {
        if self.quests_diary.selection.is_some() {
            if dy < 26 && dx < 100 {
                self.quests_diary.selection = None;
                self.quests_diary.detail_page = 0;
            } else if dy >= 276 && dx < 100 {
                self.change_detail_page(true);
            } else if dy >= 276 && (200..280).contains(&dx) {
                self.change_detail_page(false);
            } else if dy >= 276 && dx >= 280 {
                if let Some(step) = self.objective() {
                    self.atlas = Some(super::atlas::Atlas::objective(&self.player, step));
                }
            }
        } else if dy >= 276 && (dx < 100 || dx > 326) {
            self.change_page(dx < 100);
        } else if (TOP..TOP + ROW * Self::QUEST_PANEL_ROWS as i32).contains(&dy) {
            let i = self.quests_diary.offset + ((dy - TOP) / ROW) as usize;
            self.quests_diary.selection = self.quests.get(i).map(|q| q.quest);
            self.quests_diary.detail_page = 0;
            self.quests_diary.detail_pages.set(1);
        }
    }
    fn notes(&self, view: &QuestView) -> Vec<(u32, String)> {
        let Some(q) = adventures::find(view.quest) else {
            let (label, color) = status(view.stage);
            let mut rows = vec![(color, label.to_string())];
            if view.stage != 100 {
                rows.push((
                    WHITE,
                    "Follow the directions from your quest contact.".into(),
                ));
            }
            return rows;
        };
        if matches!(view.quest, 19 | 22) && view.stage != 100 {
            let step = &q.steps[usize::from(view.stage).min(q.steps.len() - 1)];
            let mut notes = vec![
                (CYAN, format!("{} ({}, {})", step.label, step.x, step.y)),
                (WHITE, step.text.into()),
            ];
            if view.quest == 22 {
                notes.push((
                    GOLD,
                    "Requirements: Black Knights' Fortress and Druidic Ritual.".into(),
                ));
                notes.push((WHITE,"Trials require empty inventory and equipment. The Makeover Mage southwest of Falador can help with Sir Leye (3,000 coins).".into()));
                notes.push((WHITE,"Speak to each examiner; solve the trial and open the exit door. Quitting or logging out resets all five rooms.".into()));
                notes.push((GOLD,"Reward: 1 QP, 1,000 Prayer, Herblore and Agility XP, Initiate sallet, Gaze of Saradomin.".into()));
            } else {
                notes.push((
                    GOLD,
                    "Reward: 4 QP, 250 Herblore XP and knowledge of Herblore.".into(),
                ));
            }
            return notes;
        }
        if view.quest == adventures::rag_and_bone_man::ID {
            use adventures::rag_and_bone_man as r;
            let v = self.rag_and_bone_man_view;
            let have = |id| {
                self.inventory
                    .iter()
                    .any(|s| s.item_id == id && s.amount > 0)
            };
            let mut rows = vec![(
                CYAN,
                "Odd Old Man (3361,3505): eight independent specimens".into(),
            )];
            if view.stage == 100 {
                rows.push((
                    GREEN,
                    "Collection complete. Previously earned rewards are preserved.".into(),
                ));
                return rows;
            }
            if view.stage == 0 {
                rows.push((
                    WHITE,
                    "Speak to the Odd Old Man to start collecting whole bones.".into(),
                ));
            }
            let state = |i: usize| {
                let b = r::BONES[i];
                if v.submitted & (1 << i) != 0 {
                    "delivered"
                } else if have(b.clean()) {
                    "polished"
                } else if v.pot == Some(i as u8) {
                    if v.boiler == 4 {
                        "ready"
                    } else {
                        "in boiler"
                    }
                } else if have(b.wet()) {
                    "vinegar"
                } else if have(b.raw) {
                    "raw"
                } else {
                    "needed"
                }
            };
            for i in (0..8).step_by(2) {
                rows.push((
                    if v.submitted & (3 << i) == 3 << i {
                        GREEN
                    } else {
                        WHITE
                    },
                    format!(
                        "{}: {} | {}: {}",
                        r::BONES[i].name,
                        state(i),
                        r::BONES[i + 1].name,
                        state(i + 1)
                    ),
                ));
            }
            rows.push((
                WHITE,
                "Vinegar: Fortunato (3085,3251). Pots: general stores.".into(),
            ));
            rows.push((
                WHITE,
                "Jug + empty pot -> vinegar pot; bone + vinegar pot.".into(),
            ));
            rows.push((
                WHITE,
                "Boiler: logs, pot, tinderbox, wait, remove-bone.".into(),
            ));
            rows.push((
                GOLD,
                "Reward: 2 QP, 500 Cooking XP and 500 Prayer XP.".into(),
            ));
            return rows;
        }
        if view.quest == adventures::heroes::ID && view.stage != 100 {
            let have = |id| {
                self.inventory
                    .iter()
                    .any(|s| s.item_id == id && s.amount > 0)
            };
            let mut notes = vec![(CYAN, "Heroes' Quest: three independent tasks".into())];
            if view.stage == 0 {
                notes.push((WHITE, "Achietties (2903,3511): 55 QP; Shield of Arrav, Lost City, Merlin's Crystal, Dragon Slayer; 25 Herblore, 50 Mining, 53 Fishing, 53 Cooking.".into()));
                notes.push((GOLD, "Tasks in any order: firebird feather, cooked lava eel, master thieves' armband. Reward: 1 QP, 29,700 XP, Heroes' Guild.".into()));
                return notes;
            }
            for (id, text) in [
                (1583, "Feather: ice gloves from the Ice Queen; firebird on Entrana."),
                (2149, "Eel: Gerrant's slime + harralander potion; oil rod, bait lava, cook."),
                (1579, "Armband: both gang plans; Gherkin / Four leaved clover; steal Pete's candlesticks."),
            ] {
                notes.push((if have(id) { GREEN } else { WHITE }, format!("{} {}", if have(id) { "Obtained:" } else { "Needed:" }, text)));
            }
            let hint = match view.stage {
                1 | 2 => "Heist: visit Straven via (3244,3382), then Katrine (3185,3386). Learn both passwords; meet Grubor and Trobert in Brimhaven.",
                3 => "Heist: wear black full helm, platebody, platelegs and show Trobert's papers to Garv. Then report to Grip.",
                4 => "Heist: Grip's key; Alfonse, Charlie, kitchen wall; cupboard lure; side door, ranged Grip fight, key ring, treasure chest.",
                5 => "Give a stolen candlestick to Straven or Katrine for the armband.",
                _ => "Bring all three proof items together to Achietties (2903,3511).",
            };
            notes.push((CYAN, hint.into()));
            notes.push((
                GOLD,
                "Reward: 1 QP, 29,700 XP over twelve skills; Heroes' Guild.".into(),
            ));
            return notes;
        }
        if view.quest == adventures::barbarian_training::ID {
            use adventures::barbarian_training as b;
            let v = self.barbarian_training_view;
            let mut rows = vec![(CYAN, "Otto (2500,3488): independent lessons".into())];
            for i in 0..7 {
                rows.push((
                    if v.stages[i] == 3 { GREEN } else { WHITE },
                    format!(
                        "{}: {}",
                        b::NAMES[i],
                        ["Not started", "Practising", "Return to Otto", "Complete"]
                            [v.stages[i] as usize]
                    ),
                ));
                rows.push((WHITE, b::TASKS[i].into()));
            }
            rows.push((
                GOLD,
                format!(
                    "Pyre blessing: {} bones at four times burial XP.",
                    v.prayer_bonus
                ),
            ));
            rows.push((
                GOLD,
                "No fixed XP or QP reward. Rod under Otto's bed; books from Otto.".into(),
            ));
            if v.spear_rejected {
                rows.push((
                    GOLD,
                    "Spear requirement: Tai Bwo Wannai Trio, or its prerequisite route: 15 Agility, 30 Cooking, 65 Fishing, Jungle Potion and 6 QP.".into(),
                ));
            }
            return rows;
        }
        if view.quest == adventures::tribal_totem::ID {
            let t = self.tribal_totem_view;
            let hint = match view.stage {
                0 => "Speak to Kangai Mau in Brimhaven (2787,3184). Requires 21 Thieving.",
                10 => "Investigate crate 2708 at the Ardougne depot; apply its label to crate 2707.",
                20 => "Ask the R.P.D.T. employee to deliver the relabelled crate.",
                25 => "Ask Cromperty (2683,3323) to teleport you to his block.",
                30 => "Read the guide book (ground at 2638,3292), ask Horacio about security, unlock the mansion door and investigate the trapped stairs before climbing. Search the upstairs chest.",
                35 => "Return the carried totem to Kangai Mau. Allow space for five cooked swordfish.",
                100 => "Quest complete. The Rantuki tribe has its totem back.",
                _ => "Follow Kangai Mau's request to recover the totem.",
            };
            return vec![
                (CYAN, hint.into()),
                (
                    WHITE,
                    format!(
                        "Guide read: {}. Door unlocked: {}. Stairs checked: {}. Chest open: {}.",
                        t.book_read, t.door_unlocked, t.stairs_checked, t.chest_open
                    ),
                ),
                (
                    GOLD,
                    "Reward: 1 QP, 1,775 Thieving XP and five cooked swordfish.".into(),
                ),
            ];
        }
        if view.quest == adventures::curse_of_zaros::ID {
            let c = self.curse_of_zaros_view;
            let mut rows = vec![
                (
                    if view.stage == 100 { GREEN } else { CYAN },
                    if view.stage == 100 {
                        "All six tales heard. The curse remains unbroken.".into()
                    } else if c.path == 0 {
                        "Speak to Valdez near Glarial's tomb (2555,3444).".into()
                    } else {
                        format!(
                            "Follow path {}. Each ghost gives one piece of clothing.",
                            c.path
                        )
                    },
                ),
                (
                    WHITE,
                    "Wear ring of visibility and ghostspeak amulet (552 or 4250).".into(),
                ),
            ];
            if c.path != 0 {
                for i in 0..6 {
                    let (s, z) = adventures::curse_of_zaros::actor_for(i, c.path);
                    rows.push((
                        if c.spoken & (1 << i) != 0 {
                            GREEN
                        } else {
                            WHITE
                        },
                        format!(
                            "{}: {}, {} (plane {}){}",
                            s.label,
                            s.x,
                            s.y,
                            z,
                            if c.spoken & (1 << i) != 0 {
                                " - heard"
                            } else {
                                ""
                            }
                        ),
                    ));
                }
            }
            rows.push((GOLD,"Six ghostly clothing pieces; 0 QP, no XP. Return to the same ghost for lost clothing.".into()));
            rows.push((WHITE,"Path 2: join Abbot Langley's order (31 Prayer) for monastery access. Use existing Slayer Tower stairs or Edgeville dungeon entrance for Viggora.".into()));
            return rows;
        }
        if view.quest == adventures::digsite::ID {
            let d = self.digsite_view;
            let mut rows=vec![(if view.stage==100 {GREEN}else{CYAN},if view.stage==100 {"Quest complete. The buried altar belongs to Zaros.".into()}else{q.steps[usize::from(view.stage).min(11)].text.into()}),
                (GOLD,"Requires 10 Agility, 10 Herblore, 25 Thieving. Reward: 2 QP, 15,300 Mining XP, 2,000 Herblore XP and two gold bars.".into())];
            for (i, name) in [
                "Green student: animal skull",
                "Purple student: teddy; final notes need an opal",
                "Orange student: special cup",
            ]
            .iter()
            .enumerate()
            {
                rows.push((
                    WHITE,
                    format!(
                        "{}; asked: {}; learned exams: {} / {} / {}",
                        name,
                        d.requested & (1 << i) != 0,
                        d.answers[0] & (1 << i) != 0,
                        d.answers[1] & (1 << i) != 0,
                        d.answers[2] & (1 << i) != 0
                    ),
                ));
            }
            rows.push((
                WHITE,
                format!(
                    "Panning permission: {}. Ropes west winch / northeast winch: {} / {}. Chest unlocked: {}.",
                    d.flags & 1 != 0,
                    d.flags & 2 != 0,
                    d.flags & 4 != 0,
                    d.flags & 8 != 0
                ),
            ));
            for (i, s) in q.steps.iter().enumerate() {
                rows.push((
                    if view.stage == 100 || i < view.stage as usize {
                        GREEN
                    } else {
                        WHITE
                    },
                    format!("{}: {} ({}, {})", i, s.text, s.x, s.y),
                ));
            }
            if view.stage >= 8 && view.stage != 100 {
                rows.push((WHITE,"Recipe: identify powder and liquid with the expert, mix nitrate + nitroglycerin, then ground charcoal, then arcenia root. Use a pestle and mortar to grind charcoal.".into()));
            }
            return rows;
        }
        if view.quest == adventures::golem::ID {
            let g = self.golem_view;
            let mut rows=vec![(if view.stage==100 {GREEN} else {CYAN},
                if view.stage==100 {"Quest complete. The golem's mind is at rest.".into()}
                else {q.steps[usize::from(view.stage).min(8)].text.into()}),
                (GOLD,"Requires 20 Crafting, 25 Thieving. Reward: 1 QP, 1,000 Crafting and 1,000 Thieving XP.".into()),
                (WHITE,format!("Soft clay repairs: {}/4.",g.clay_used))];
            let flag = |bit: u8| {
                if g.flags & (1u8 << bit) != 0 {
                    "yes"
                } else {
                    "no"
                }
            };
            rows.push((
                WHITE,
                format!(
                    "Read letter: {}; notes: {}. Statuette placed: {}.",
                    flag(0),
                    flag(1),
                    flag(2)
                ),
            ));
            rows.push((
                WHITE,
                format!(
                    "Door open: {}; demon seen: {}; gems taken: {}.",
                    flag(4),
                    flag(5),
                    flag(6)
                ),
            ));
            if g.flags & 8 != 0 {
                rows.push((
                    WHITE,
                    format!(
                        "Statue turns NW, SW, NE, SE: {:?} (0 right, 1 left).",
                        g.rotations
                    ),
                ));
            }
            return rows;
        }
        if view.quest == adventures::jungle_potion::ID {
            let mut notes = vec![(CYAN, "Jungle Potion — fresh herbs for Trufitus".into())];
            match view.stage {
                0 => notes.push((WHITE,"Speak to Trufitus in Tai Bwo Wannai (2808,3086). Cleaning the herbs requires Druidic Ritual and level 3 Herblore.".into())),
                1..=10 => {
                    let h = &adventures::jungle_potion::HERBS[usize::from((view.stage-1)/2)];
                    if view.stage == h.requested {
                        notes.push((WHITE,h.clue.into()));
                        notes.push((CYAN,format!("Search {} ({}, {}). Pick this herb yourself.",h.object.label,h.object.x,h.object.y)));
                    } else {
                        notes.push((WHITE,format!("You picked {}. Clean it, then bring it to Trufitus in your backpack.",item_name(h.grimy))));
                    }
                    if view.stage >= 9 {
                        notes.push((WHITE,"Search the rocks at 2823,3120 to enter the pothole caverns. Climb the hand holds at 2830,9523 to leave.".into()));
                    }
                }
                11 => notes.push((WHITE,"All five herbs have been delivered. Speak to Trufitus to receive his Herblore training.".into())),
                100 => notes.push((GREEN,"Quest complete. Trufitus has communed with the gods. Tell Timfraku the good news.".into())),
                _ => {}
            }
            notes.push((GOLD,"Reward: 1 QP and 775 Herblore XP. Cleaning each herb gives its normal 2.5 base XP.".into()));
            return notes;
        }
        if view.quest == adventures::tears_of_guthix::ID {
            return vec![
                (CYAN, "Tears of Guthix — Juna guards the cavern on plane 2.".into()),
                (WHITE, if view.stage == 100 { "Quest complete. Return with both hands free after six days and either one new QP or 100,000 new total XP. Collect blue tears and avoid green streams." } else if view.stage == 0 { "Tell Juna a story. Requirements: 43 QP, 49 Firemaking, 20 Crafting, 20 Mining. Enter the swamp caves with a rope at 3169,3173." } else { "Prepare a lit sapphire lantern, attract a light creature to cross the chasm, mine magic stone and carve it with a chisel. Give the bowl to Juna." }.into()),
                (GOLD, "Quest reward: 1 QP, 1,000 Crafting XP and access to the timed Tears activity. Juna keeps the bowl.".into()),
            ];
        }
        if view.quest == adventures::nature_spirit::ID {
            let step = &q.steps[usize::from(view.stage).min(q.steps.len() - 1)];
            return vec![
                (
                    CYAN,
                    if view.stage == 100 {
                        "Quest complete. Return to the grotto for sickle and pouch recovery.".into()
                    } else {
                        step.text.into()
                    },
                ),
                (
                    GOLD,
                    "Reward: 2 QP, 3,000 Crafting XP, 2,000 Hitpoints XP and 2,000 Defence XP."
                        .into(),
                ),
            ];
        }
        if view.quest == adventures::family_crest::ID {
            let step = &q.steps[usize::from(view.stage).min(q.steps.len() - 1)];
            return vec![
                (if view.stage == 100 { GREEN } else { CYAN }, if view.stage == 100 { "Quest complete".into() } else { format!("{} ({}, {})", step.label, step.x, step.y) }),
                (WHITE, if view.stage == 100 { "The brothers can enchant your gauntlets. The first conversion is free, later changes cost 25,000 coins. Dimintheis replaces lost gauntlets.".into() } else {step.text.into()}),
                (WHITE, "Caleb needs all five cooked fish. Avan needs perfect ruby ring and necklace from Witchaven gold. Cure Johnathon upstairs with regular antipoison. Land all four Blast spells on Chronozon before the finishing hit. Combine the three crest parts.".into()),
                (GOLD, "Reward: 1 QP and family gauntlets. No completion XP.".into()),
            ];
        }
        if view.quest == adventures::priest_in_peril::ID {
            let mut notes = if view.stage == 100 {
                vec![(GREEN, "Quest complete. The Salve is protected; the holy barrier and route to Canifis are open.".into())]
            } else {
                let step = &q.steps[usize::from(view.stage).min(18)];
                vec![
                    (CYAN, format!("{} ({}, {})", step.label, step.x, step.y)),
                    (WHITE, step.text.into()),
                ]
            };
            notes.push((WHITE, "Mausoleum entrance: 3405,3506. Temple stairs: 3412,3489; Drezel's prison is on plane 2. Click the monument, well, cell door or coffin with the required item in your pack to offer it.".into()));
            if view.stage == 18 {
                notes.push((CYAN, "After Rune Mysteries, bring a pickaxe to Sedridor at 3209,3162 to reach the rune essence mine. Deliver 50 unnoted rune or pure essence in any batches; Drezel tells you the remaining amount.".into()));
            }
            notes.push((
                GOLD,
                "Reward: 1 QP, 1,406 Prayer XP, Wolfbane and passage to Canifis.".into(),
            ));
            return notes;
        }
        if view.quest == adventures::lost_city::ID {
            let mut notes = if view.stage == 100 {
                vec![(GREEN, "Quest complete. Zanaris is accessible through the swamp shed with a dramen staff equipped.".into())]
            } else {
                let step = &q.steps[usize::from(view.stage).min(21)];
                vec![
                    (CYAN, format!("{} ({}, {})", step.label, step.x, step.y)),
                    (WHITE, step.text.into()),
                ]
            };
            if view.stage == 0 {
                notes.push((WHITE, "Completion needs level 31 Crafting, level 36 Woodcutting and victory over a level 101 Tree Spirit. You can start before reaching those skill levels.".into()));
            }
            if view.stage == 20 {
                notes.push((WHITE, "Bank weapons, armour, axes and summoned familiars before boarding in Port Sarim (3048,3236). Bring a knife. Dungeon zombies can drop a bronze axe.".into()));
                notes.push((WHITE, "The Entrana ladder drains prayer to two points and only goes down. The magic door exits to deep Wilderness.".into()));
            }
            if view.stage == 21 {
                notes.push((GREEN, "The Tree Spirit is defeated. Cut a branch, use a knife on it, then enter the shed from the west with the staff equipped.".into()));
            }
            notes.push((GOLD, "Reward includes 3 QP and access to Zanaris.".into()));
            return notes;
        }
        if view.quest == adventures::gertrude::ID && view.stage != 100 {
            let s = &adventures::gertrude::QUEST.steps[usize::from(view.stage).min(60)];
            return vec![
                (CYAN, format!("{} ({}, {})", s.label, s.x, s.y)),
                (WHITE, s.text.into()),
                (WHITE, "Offer milk, seasoned sardine and the rescued kitten through Fluffs' dialogue upstairs. Make seasoned sardine by using doogle leaves on a raw sardine.".into()),
                (GOLD, "Reward: 1 QP, 1,525 Cooking XP, a kitten, chocolate cake and stew.".into()),
            ];
        }
        if view.quest == 24 && view.stage != 100 {
            return vec![
                (CYAN, "Witch's House: retrieve the boy's ball".into()),
                (
                    WHITE,
                    adventures::witch_house::QUEST.steps[if view.stage == 0 { 0 } else { 10 }]
                        .text
                        .into(),
                ),
                (GOLD, "Reward: 4 QP and 6,325 Hitpoints XP.".into()),
            ];
        }
        if view.quest == adventures::death_plateau::ID && view.stage != 100 {
            let q = &adventures::death_plateau::QUEST;
            let s = &q.steps[usize::from(view.stage).min(26)];
            let mut notes = vec![
                (CYAN, format!("{} ({}, {})", s.label, s.x, s.y)),
                (WHITE, s.text.into()),
            ];
            if view.stage >= 19 {
                notes.push((GREEN, "Equipment room unlocked.".into()));
            }
            if view.stage >= 25 {
                notes.push((GREEN, "Tenzing supplied; secret way map obtained.".into()));
            }
            if view.stage == 26 {
                notes.push((
                    GREEN,
                    "Secret path checked: safe for the Imperial Guard.".into(),
                ));
            }
            notes.push((
                GOLD,
                "Reward: 1 QP, 3,000 Attack XP, steel claws, claw smithing.".into(),
            ));
            return notes;
        }
        if view.quest == adventures::troll_stronghold::ID && view.stage != 100 {
            let step = &adventures::troll_stronghold::STAGES[usize::from(view.stage).min(11)];
            let mut notes = vec![
                (CYAN, format!("{} ({}, {})", step.label, step.x, step.y)),
                (WHITE, step.text.into()),
            ];
            for (done, text) in [
                (view.stage >= 5, "Dad defeated; arena route open."),
                (
                    view.stage >= 8,
                    "Prison door unlocked; secret entrance available.",
                ),
                (view.stage == 9 || view.stage >= 11, "Eadgar rescued."),
                (view.stage == 10 || view.stage >= 11, "Godric rescued."),
            ] {
                if done {
                    notes.push((GREEN, text.into()));
                }
            }
            notes.push((
                GOLD,
                "Reward: 1 QP and two 10,000 XP lamps (level 30 minimum).".into(),
            ));
            return notes;
        }
        let i = view.stage as usize;
        let mut notes = Vec::new();
        if let Some(s) = q.steps.get(i) {
            let verb = match s.kind {
                Kind::Talk => "Talk to",
                Kind::Inspect => "Inspect",
                Kind::Defeat => "Defeat",
            };
            notes.push((
                CYAN,
                format!(
                    "{} / {}    {verb} {}  ({}, {})",
                    i + 1,
                    q.steps.len(),
                    s.label,
                    s.x,
                    s.y
                ),
            ));
            notes.push((WHITE, s.text.into()));
            if !s.take.is_empty() {
                notes.push((GOLD, format!("Bring {}", items(s.take))));
            }
            if i == 0 {
                let mut gates = Vec::new();
                if q.min_qp > 0 {
                    gates.push(format!("{} QP", q.min_qp));
                }
                for id in q.requires {
                    if let Some(req) = self.quests.iter().find(|v| v.quest == *id) {
                        gates.push(req.name.clone());
                    }
                }
                gates.extend(
                    q.skills
                        .iter()
                        .map(|&(id, level)| format!("{level} {}", skill(id))),
                );
                if !gates.is_empty() {
                    notes.push((GOLD, format!("Requires {}", gates.join(", "))));
                }
            } else {
                notes.push((GRAY, format!("Previous step — {}", q.steps[i - 1].text)));
            }
            if q.id == 31 && i == 0 {
                notes.push((CYAN, "Enter the swamp cave at 3169, 3172.".into()));
            }
            if q.id == 48 && matches!(i, 7 | 8 | 22 | 25 | 30) {
                notes.push((
                    CYAN,
                    "Glider at 2478, 3482. Boat at 2897, 2720. Return from 2800, 2707.".into(),
                ));
            }
        } else if i == 100 {
            notes.push((GREEN, "Quest complete".into()));
        }
        if view.stage == 100 {
            let service = match q.id {
                53 => Some("Tunnel: White Wolf Mountain entrances at2818,3485 and2876,3479."),
                50 => Some("West Ardougne gates are open at2558,3301 and2557,3301."),
                60 => Some("Thormac at2704,3405 enchants an elemental battlestaff for40,000 coins. Bring the staff."),
                62 => Some("Bert at2549,3101 delivers84 buckets of sand to your bank each day."),
                64 => Some("Nulodion at3012,3451 sells cannon parts and the complete set for750,000 coins. Cannon deployment is not available yet."),
                _ => None,
            };
            if let Some(text) = service {
                notes.push((CYAN, text.into()));
            }
        }
        let mut rewards = vec![format!("{} QP", q.qp)];
        rewards.extend(q.xp.iter().map(|&(id, n)| {
            let amount = if q.xp_tenths == 0 {
                n.to_string()
            } else {
                format!("{n}.{}", q.xp_tenths)
            };
            format!("{amount} {} XP", skill(id))
        }));
        if !q.items.is_empty() {
            rewards.push(items(q.items));
        }
        if !q.xp_choice.is_empty() {
            let prefix = if q.lesson_count == 1 {
                "one of".to_string()
            } else {
                format!("{} lessons, each one of", q.lesson_count)
            };
            rewards.push(format!(
                "{prefix} {}",
                q.xp_choice
                    .iter()
                    .map(|&(id, n)| format!("{n} {} XP", skill(id)))
                    .collect::<Vec<_>>()
                    .join(" / ")
            ));
        }
        if !q.item_choice.is_empty() {
            rewards.push(format!("one of {}", items(q.item_choice)));
        }
        notes.push((GOLD, format!("Rewards — {}", rewards.join(", "))));
        notes
    }
    pub(super) fn draw_journal(&self, screen: &mut Screen, font: &mut Font) {
        let (x, y, w, h) = Self::quest_rect(screen.width as i32);
        screen.blend_rect(x, y, w, h, BLACK, 236);
        screen.rect_outline(x, y, w, h, GOLD);
        if !self.quests_diary.areas.is_empty() {
            font.draw(screen, x + w - 80, y + 6, 13, CYAN, true, "Diaries >");
        }
        if let Some(view) = self
            .quests
            .iter()
            .find(|q| Some(q.quest) == self.quests_diary.selection)
        {
            font.draw(screen, x + 10, y + 6, 13, CYAN, true, "< Quests");
            let title = font.fit_prefix(14, true, &view.name, w - 180);
            font.draw(screen, x + 95, y + 6, 14, GOLD, true, title);
            if self.objective().is_some() {
                font.draw(
                    screen,
                    x + w - 132,
                    y + h - 25,
                    13,
                    CYAN,
                    true,
                    "Show on map >",
                );
            }
            let pages = self.detail_layout(view, font, w - 26, h - 76);
            self.quests_diary.detail_pages.set(pages.len());
            let current = self.quests_diary.detail_page.min(pages.len() - 1);
            for (color, ry, text) in &pages[current] {
                font.draw(screen, x + 13, y + 36 + *ry, 13, *color, false, text);
            }
            if pages.len() > 1 {
                font.draw(
                    screen,
                    x + 10,
                    y + h - 25,
                    13,
                    if current > 0 { CYAN } else { GRAY },
                    true,
                    "< Previous",
                );
                font.draw(
                    screen,
                    x + 108,
                    y + h - 25,
                    13,
                    GOLD,
                    true,
                    &format!("{} / {}", current + 1, pages.len()),
                );
                font.draw(
                    screen,
                    x + 205,
                    y + h - 25,
                    13,
                    if current + 1 < pages.len() {
                        CYAN
                    } else {
                        GRAY
                    },
                    true,
                    "Next >",
                );
            }
            return;
        }
        let done = self.quests.iter().filter(|q| q.stage == 100).count();
        font.draw(
            screen,
            x + 10,
            y + 6,
            14,
            GOLD,
            true,
            &format!("Quest Journal     {done} / {} complete", self.quests.len()),
        );
        let offset = self.quests_diary.offset;
        for (i, q) in self
            .quests
            .iter()
            .skip(offset)
            .take(Self::QUEST_PANEL_ROWS)
            .enumerate()
        {
            let ry = y + TOP + ROW * i as i32;
            if i % 2 == 0 {
                screen.blend_rect(x + 6, ry, w - 12, ROW, WHITE, 14);
            }
            let (label, color) = status(q.stage);
            let name = font.fit_prefix(13, false, &q.name, w - 130);
            font.draw(
                screen,
                x + 13,
                ry + 2,
                13,
                if q.stage == 0 { WHITE } else { color },
                false,
                name,
            );
            font.draw(screen, x + w - 100, ry + 2, 12, color, false, label);
        }
        let last = self.last_quest_page();
        font.draw(
            screen,
            x + 10,
            y + h - 23,
            13,
            if offset > 0 { CYAN } else { GRAY },
            true,
            "< Previous",
        );
        font.draw(
            screen,
            x + w - 65,
            y + h - 23,
            13,
            if offset < last { CYAN } else { GRAY },
            true,
            "Next >",
        );
        font.draw(
            screen,
            x + 175,
            y + h - 23,
            13,
            GOLD,
            true,
            &format!(
                "Page {} / {}",
                1 + offset / Self::QUEST_PANEL_ROWS,
                1 + last / Self::QUEST_PANEL_ROWS
            ),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SessionEvent;
    #[test]
    fn jungle_potion_journal_tracks_requested_picked_cavern_and_reward_stages() {
        let game = GameState::new(None, "World".into(), "player".into());
        for (stage, expected) in [
            (0, "Druidic Ritual"),
            (1, "Snake Weed"),
            (2, "Clean it"),
            (3, "Ardrigal"),
            (4, "Clean it"),
            (5, "Sito Foil"),
            (6, "Clean it"),
            (7, "Volencia Moss"),
            (8, "Clean it"),
            (9, "Rogue's Purse"),
            (10, "Clean it"),
            (11, "All five"),
            (100, "Quest complete"),
        ] {
            let notes = game
                .notes(&QuestView {
                    quest: 38,
                    stage,
                    name: "Jungle Potion".into(),
                })
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                notes.to_lowercase().contains(&expected.to_lowercase()),
                "stage {stage}: {notes}"
            );
            assert!(notes.contains("1 QP") && notes.contains("775"));
            if stage == 9 || stage == 10 {
                assert!(notes.contains("2823,3120"));
            }
        }
        for id in [1525, 1527, 1529, 1531, 1533] {
            assert_eq!(
                crate::game::item_action_for(id),
                rs2009_protocol::packets::item_action::CLEAN
            );
        }
    }

    #[test]
    fn gertrude_journal_has_original_stages_deliveries_and_rewards() {
        let game = GameState::new(None, "World".into(), "player".into());
        for (stage, clue) in [
            (0, "Gertrude"),
            (10, "100 coins"),
            (20, "milk"),
            (30, "sardine"),
            (40, "crates"),
            (50, "kitten"),
            (60, "Gertrude"),
        ] {
            let notes = game
                .notes(&QuestView {
                    quest: 27,
                    stage,
                    name: "Gertrude's Cat".into(),
                })
                .into_iter()
                .map(|row| row.1)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(notes.contains(clue), "stage {stage}: {notes}");
            assert!(notes.contains("dialogue"));
            assert!(notes.contains("1,525"));
        }
        for id in 1555..=1560 {
            assert_eq!(
                crate::game::item_action_for(id),
                rs2009_protocol::packets::item_action::SUMMON
            );
        }
    }

    #[test]
    fn heroes_journal_shows_all_three_independent_tasks_and_source_rewards() {
        let game = GameState::new(None, "World".into(), "player".into());
        let notes = game
            .notes(&QuestView {
                quest: 21,
                stage: 1,
                name: "Heroes' Quest".into(),
            })
            .into_iter()
            .map(|row| row.1)
            .collect::<Vec<_>>()
            .join(" ");
        for text in [
            "Ice Queen",
            "harralander",
            "Gherkin",
            "Four leaved clover",
            "29,700",
        ] {
            assert!(notes.contains(text), "missing {text}");
        }
    }

    #[test]
    fn witch_house_journal_shows_source_security_and_four_forms() {
        assert_eq!(
            crate::game::item_action_for(2408),
            rs2009_protocol::packets::item_action::CHECK
        );
        assert_eq!(crate::game::item_action_label(2408), "Read");
        let game = GameState::new(None, "World".into(), "player".into());
        for stage in [0, 10, 100] {
            let notes = game
                .notes(&QuestView {
                    quest: 24,
                    stage,
                    name: "Witch's House".into(),
                })
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join(" ");
            if stage == 10 {
                for text in [
                    "diary",
                    "leather gloves",
                    "cheese",
                    "magnet",
                    "fountain",
                    "four forms",
                ] {
                    assert!(notes.contains(text), "missing {text}");
                }
            }
            if stage == 100 {
                assert!(notes.contains("Quest complete"));
            }
        }
    }
    #[test]
    fn death_plateau_journal_keeps_original_stages_and_path_survey_visible() {
        let game = GameState::new(None, "World".into(), "player".into());
        let notes = |stage| {
            game.notes(&QuestView {
                quest: 20,
                stage,
                name: "Death Plateau".into(),
            })
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" ")
        };
        assert!(notes(12).contains("Asgarnian ale"));
        assert!(notes(25).contains("2866, 3609"));
        assert!(!notes(25).contains("Secret path checked"));
        assert!(notes(26).contains("Secret path checked"));
        assert!(notes(100).contains("Quest complete"));
    }
    #[test]
    fn troll_stronghold_journal_tracks_independent_rescues_and_real_rewards() {
        let game = GameState::new(None, "World".into(), "player".into());
        let notes = |stage| {
            game.notes(&QuestView {
                quest: 23,
                stage,
                name: "Troll Stronghold".into(),
            })
            .into_iter()
            .map(|(_, line)| line)
            .collect::<Vec<_>>()
        };
        assert!(notes(0).iter().any(|l| l.contains("Death Plateau")));
        for stage in [8, 9, 10, 11] {
            let rows = notes(stage);
            assert_eq!(
                rows.iter().any(|l| l == "Eadgar rescued."),
                stage == 9 || stage == 11
            );
            assert_eq!(
                rows.iter().any(|l| l == "Godric rescued."),
                stage == 10 || stage == 11
            );
            assert!(rows.last().unwrap().contains("two 10,000 XP lamps"));
        }
    }
    #[test]
    fn heroes_journal_keeps_independent_tasks_and_solo_heist_visible() {
        let game = GameState::new(None, "World".into(), "player".into());
        let notes = |stage| {
            game.notes(&QuestView {
                quest: 21,
                stage,
                name: "Heroes' Quest".into(),
            })
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" ")
        };
        assert!(notes(0).contains("55 QP"));
        assert!(notes(0).contains("29,700 XP"));
        for stage in 1..=6 {
            let text = notes(stage);
            assert!(text.contains("Feather:"));
            assert!(text.contains("Eel:"));
            assert!(text.contains("Armband:"));
        }
        assert!(notes(4).contains("ranged Grip fight"));
        assert!(notes(5).contains("stolen candlestick"));
    }

    #[test]
    fn journal_shows_each_lesson_and_fractional_completion_xp() {
        let game = GameState::new(None, "World".into(), "player".into());
        let rewards = |id| {
            let quest = adventures::find(id).unwrap();
            let view = QuestView {
                quest: id,
                stage: 0,
                name: quest.name.into(),
            };
            game.notes(&view).pop().unwrap().1
        };
        let tourist = rewards(208);
        assert!(tourist.contains("2 lessons"));
        for skill in ["Fletching", "Agility", "Smithing", "Thieving"] {
            assert!(tourist.contains(&format!("4650 {skill} XP")));
        }
        let shadow = rewards(25);
        assert!(!shadow.contains("2 lessons"));
        assert!(shadow.contains("one of 10000 Attack XP"));
        let trials = rewards(44);
        assert!(trials.contains("2812.4 Strength XP"));
        assert!(trials.contains("2812.4 Woodcutting XP"));
    }

    #[test]
    fn recruitment_source_journal_and_alchemical_notes_are_playable() {
        let game = GameState::new(None, "World".into(), "player".into());
        for stage in [0, 1, 2, 3] {
            let notes = game.notes(&QuestView {
                quest: 22,
                stage,
                name: "Recruitment Drive".into(),
            });
            assert!(notes.iter().any(|(_, s)| s.contains("Druidic Ritual")));
            assert!(notes.iter().any(|(_, s)| s.contains("five")));
            assert!(notes.iter().any(|(_, s)| s.contains("1,000")));
        }
        assert_eq!(
            super::super::item_action_for(5588),
            rs2009_protocol::packets::item_action::CHECK
        );
        assert_eq!(super::super::item_action_label(5588), "Read");
    }

    #[test]
    fn priest_in_peril_explains_original_steps_and_partial_essence_batches() {
        let game = GameState::new(None, "World".into(), "player".into());
        for stage in [0, 10, 11, 12, 13, 14, 15, 16, 17, 18, 100] {
            let notes = game.notes(&QuestView {
                quest: 204,
                stage,
                name: "Priest in Peril".into(),
            });
            assert!(notes.iter().any(|(_, s)| s.contains("1,406 Prayer XP")));
            assert_eq!(
                notes.iter().any(|(_, s)| s.contains("Sedridor")),
                stage == 18
            );
            if stage == 14 {
                assert!(notes
                    .iter()
                    .any(|(_, s)| s.contains("golden key") && s.contains("iron key")));
            }
            if stage == 15 {
                assert!(notes
                    .iter()
                    .any(|(_, s)| s.contains("bless") && s.contains("coffin")));
            }
        }
    }

    #[test]
    fn pages_and_objectives_track_server_updates_without_diaries() {
        let mut g = GameState::new(None, "World".into(), "player".into());
        g.quest_open = true;
        let mut rows: Vec<_> = adventures::all()
            .map(|q| QuestView {
                quest: q.id,
                stage: 0,
                name: q.name.into(),
            })
            .collect();
        g.handle_event(SessionEvent::QuestList(rows.clone()));
        let (x, y, w, h) = GameState::quest_rect(765);
        let pt = |dx: i32, dy: i32| ((x + dx) as f32, (y + dy) as f32);
        assert!(!g.quest_scroll(765, pt(-1, 5), false));
        g.journal_press(765, pt(w - 35, h - 15), false);
        assert_eq!(g.quests_diary.offset, 12);
        g.journal_press(765, pt(30, TOP + 4), false);
        assert_eq!(g.quests_diary.selection, Some(rows[12].quest));
        rows[12].stage = 1;
        g.handle_event(SessionEvent::QuestList(rows));
        let q = &g.quests[12];
        assert!(g.notes(q)[0]
            .1
            .contains(adventures::find(q.quest).unwrap().steps[1].label));
        g.journal_press(765, pt(w - 50, h - 20), false);
        assert!(g.atlas.take().is_some());
        g.journal_press(765, pt(40, 10), false);
        for _ in 0..20 {
            assert!(g.quest_scroll(765, pt(30, 40), false));
        }
        assert_eq!(g.quests_diary.offset, g.last_quest_page());
        g.journal_press(765, pt(40, h - 10), false);
        assert_eq!(g.quests_diary.offset, g.last_quest_page() - 12);
    }
    #[test]
    fn lost_city_journal_explains_original_skill_boat_and_shed_requirements() {
        let game = GameState::new(None, "World".into(), "player".into());
        for (stage, expected) in [
            (0, vec!["31 Crafting", "36 Woodcutting", "101 Tree Spirit"]),
            (10, vec!["Shamus", "tree"]),
            (
                20,
                vec!["Port Sarim", "bronze axe", "Wilderness", "two points"],
            ),
            (21, vec!["defeated", "knife", "west", "equipped"]),
            (100, vec!["Quest complete", "Zanaris", "3 QP"]),
        ] {
            let notes = game
                .notes(&QuestView {
                    quest: 28,
                    stage,
                    name: "Lost City".into(),
                })
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join(" ");
            for text in expected {
                assert!(notes.contains(text), "stage {stage} missing {text}");
            }
        }
    }
    #[test]
    fn completed_family_and_kandarin_journals_show_postquest_services() {
        let game = GameState::new(None, "World".into(), "player".into());
        for (id, expected) in [
            (32, "25,000 coins"),
            (62, "84 buckets"),
            (60, "40,000 coins"),
            (64, "750,000 coins"),
            (53, "Tunnel"),
            (50, "West Ardougne"),
        ] {
            let rows = game.notes(&QuestView {
                quest: id,
                stage: 100,
                name: adventures::find(id).unwrap().name.into(),
            });
            assert!(rows.iter().any(|(_, s)| s.contains(expected)), "quest{id}");
            if id == 32 {
                assert_eq!(rows[0].1, "Quest complete");
            }
        }
    }
    #[test]
    fn digsite_journal_source_stages_students_and_map_objectives() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        game.digsite_view = rs2009_protocol::packets::DigsiteView {
            requested: 7,
            answers: [7, 7, 5],
            flags: 15,
        };
        for stage in (0..=11).chain([100]) {
            let rows = game.notes(&QuestView {
                quest: 29,
                stage,
                name: "The Digsite".into(),
            });
            let text = rows
                .iter()
                .map(|(_, s)| s.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            assert!(text.contains("Panning permission: true"));
            assert!(text.contains("Ropes west winch / northeast winch"));
            assert!(text.contains("learned exams: true / true / false"));
            assert!(text.contains("15,300 Mining"));
            assert!(text.contains("3364, 3342"));
            assert!(text.contains("special cup"));
            if stage == 100 {
                assert!(text.contains("Quest complete"));
            }
        }
        game.quests = vec![QuestView {
            quest: 29,
            stage: 5,
            name: "The Digsite".into(),
        }];
        game.quests_diary.selection = Some(29);
        assert_eq!(game.objective().unwrap().id, 617);
        game.digsite_view.answers[2] = 7;
        assert_eq!(game.objective().unwrap().id, 618);
        game.quests[0].stage = 8;
        let winch = game.objective().unwrap();
        assert_eq!((winch.id, winch.x, winch.y), (2350, 3352, 3417));
        for (stage, item, object) in [(6, 681, 2376), (11, 699, 17367)] {
            game.quests[0].stage = stage;
            assert_eq!(game.objective().unwrap().id, object);
            let expected = if stage == 6 {
                (3353, 3408)
            } else {
                (3373, 9746)
            };
            assert_eq!(
                (game.objective().unwrap().x, game.objective().unwrap().y),
                expected
            );
            game.inventory.push(rs2009_protocol::packets::InvItemView {
                slot: 0,
                item_id: item,
                amount: 0,
                name: "Find".into(),
            });
            assert_eq!(game.objective().unwrap().id, object);
            game.inventory[0].amount = 1;
            assert_eq!(game.objective().unwrap().id, 619);
            game.inventory.clear();
            assert_eq!(game.objective().unwrap().id, object);
        }
    }
    #[test]
    fn golem_journal_tracks_source_stages_and_saved_flags() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        game.golem_view = rs2009_protocol::packets::GolemView {
            clay_used: 4,
            flags: 127,
            rotations: [1, 1, 0, 0],
        };
        for stage in (0..=8).chain([100]) {
            let rows = game.notes(&QuestView {
                quest: 207,
                stage,
                name: "The Golem".into(),
            });
            let text = rows
                .iter()
                .map(|(_, s)| s.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            assert!(text.contains("4/4"));
            assert!(text.contains("notes: yes"));
            assert!(text.contains("gems taken: yes"));
            assert!(text.contains("[1, 1, 0, 0]"));
            if stage == 100 {
                assert!(text.contains("Quest complete"));
            }
        }
    }
    #[test]
    fn curse_of_zaros_journal_uses_saved_path_and_independent_flags() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        game.quests = vec![QuestView {
            quest: 26,
            stage: 2,
            name: "Curse of Zaros".into(),
        }];
        game.quests_diary.selection = Some(26);
        for path in 1..=3 {
            game.curse_of_zaros_view =
                rs2009_protocol::packets::CurseOfZarosView { path, spoken: 3 };
            assert_eq!(
                game.objective().unwrap().id,
                adventures::curse_of_zaros::actor_for(2, path).0.id
            );
            let text = game
                .notes(&game.quests[0])
                .into_iter()
                .map(|(_, s)| s)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(text.contains(&format!("path {}", path)));
            assert!(text.contains("Valdez: 2555, 3444 (plane 0) - heard"));
            assert!(text.contains("0 QP, no XP"));
        }
        game.quests[0].stage = 100;
        assert!(game.objective().is_none());
        assert!(game.notes(&game.quests[0])[0]
            .1
            .contains("curse remains unbroken"));
    }
}

#[cfg(test)]
mod tribal_totem_tests {
    use super::*;
    #[test]
    fn tribal_totem_journal_source_stages_and_session_snapshot() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        for (stage, text) in [
            (0, "21 Thieving"),
            (10, "2708"),
            (20, "employee"),
            (25, "Cromperty"),
            (30, "stairs"),
            (35, "Kangai"),
            (100, "Quest complete"),
        ] {
            let v = QuestView {
                quest: 39,
                stage,
                name: "Tribal Totem".into(),
            };
            assert!(game.notes(&v).iter().any(|(_, s)| s.contains(text)));
        }
        let view = rs2009_protocol::adventures::tribal_totem::View {
            book_read: true,
            door_unlocked: true,
            stairs_checked: true,
            chest_open: true,
        };
        game.handle_event(crate::game::SessionEvent::TribalTotemView(view));
        assert_eq!(game.tribal_totem_view, view);
        game.handle_event(crate::game::SessionEvent::Disconnected("closed".into()));
        assert_eq!(game.tribal_totem_view, Default::default());
        assert_eq!(
            crate::game::item_action_for(1856),
            rs2009_protocol::packets::item_action::READ
        );
    }
}

#[cfg(test)]
mod tribal_objective_tests {
    use super::*;
    #[test]
    fn tribal_totem_source_stages_keep_map_objectives() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        game.quests_diary.selection = Some(adventures::tribal_totem::ID);
        game.quests = vec![QuestView {
            quest: 39,
            stage: 0,
            name: "Tribal Totem".into(),
        }];
        for (stage, object) in [
            (0, 846),
            (10, 2708),
            (20, 843),
            (25, 844),
            (30, 2705),
            (35, 846),
        ] {
            game.quests[0].stage = stage;
            assert_eq!(game.objective().unwrap().id, object);
            game.quest_press(300, 280);
            assert!(game.atlas.take().is_some());
        }
        game.quests[0].stage = 30;
        game.tribal_totem_view.door_unlocked = true;
        assert_eq!(game.objective().unwrap().id, 2711);
        game.tribal_totem_view.stairs_checked = true;
        assert_eq!(game.objective().unwrap().id, 2709);
        game.quests[0].stage = 100;
        assert!(game.objective().is_none());
    }
}

#[cfg(test)]
mod barbarian_training_tests {
    use super::*;
    #[test]
    fn barbarian_training_journal_snapshot_and_reset() {
        use rs2009_protocol::adventures::barbarian_training as b;
        let mut game = GameState::new(None, "World".into(), "player".into());
        let v = b::View {
            stages: [1, 2, 3, 0, 0, 3, 2],
            prayer_bonus: 7,
            spear_rejected: true,
        };
        game.handle_event(super::super::SessionEvent::BarbarianTrainingView(v));
        let rows = game.notes(&QuestView {
            quest: b::ID,
            stage: 1,
            name: "Barbarian Training".into(),
        });
        for hint in [
            "Heavy rod fishing: Practising",
            "Barehand fishing: Return to Otto",
            "Potion mixes: Complete",
            "Trio",
            "7 bones",
            "No fixed XP",
        ] {
            assert!(rows.iter().any(|(_, s)| s.contains(hint)), "{hint}");
        }
        game.handle_event(crate::game::SessionEvent::Disconnected("closed".into()));
        assert_eq!(game.barbarian_training_view, Default::default());
        assert_eq!(
            super::super::item_action_for(11340),
            rs2009_protocol::packets::item_action::READ
        );
        assert_eq!(
            super::super::item_action_for(11339),
            rs2009_protocol::packets::item_action::READ
        );
    }
}

#[cfg(test)]
mod barbarian_pagination_tests {
    use super::*;
    #[test]
    fn barbarian_detail_layout_and_wheel_buttons_reach_all_notes_without_clipping() {
        let mut g = GameState::new(None, "World".into(), "player".into());
        g.quest_open = true;
        g.quests = vec![
            QuestView {
                quest: 68,
                stage: 1,
                name: "Barbarian Training".into(),
            },
            QuestView {
                quest: 21,
                stage: 1,
                name: "Other quest".into(),
            },
        ];
        g.barbarian_training_view.prayer_bonus = 42;
        let mut font = Font::embedded();
        let mut screen = Screen::new(765, 503);
        let (x, y, w, h) = GameState::quest_rect(765);
        let pt = |dx, dy| ((x + dx) as f32, (y + dy) as f32);
        g.quest_press(20, TOP + 1);
        g.draw_journal(&mut screen, &mut font);
        let pages = g.detail_layout(&g.quests[0], &mut font, w - 26, h - 76);
        assert!(pages.len() > 1);
        let actual = pages
            .iter()
            .flatten()
            .map(|(_, _, s)| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let expected = g
            .notes(&g.quests[0])
            .into_iter()
            .map(|(_, s)| s)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            actual.split_whitespace().collect::<Vec<_>>(),
            expected.split_whitespace().collect::<Vec<_>>()
        );
        assert!(actual.contains("Pyre ships") && actual.contains("42 bones"));
        for page in &pages {
            for (_, ry, line) in page {
                assert!(*ry >= 0 && ry + 16 <= h - 76);
                assert!(font.width(13, line) <= w - 26);
            }
        }
        assert!(!g.quest_scroll(765, pt(-1, 40), false));
        assert_eq!(g.quests_diary.detail_page, 0);
        for _ in 1..pages.len() {
            assert!(g.quest_scroll(765, pt(30, 40), false));
            g.draw_journal(&mut screen, &mut font);
        }
        assert_eq!(g.quests_diary.detail_page, pages.len() - 1);
        g.quest_scroll(765, pt(30, 40), false);
        assert_eq!(g.quests_diary.detail_page, pages.len() - 1);
        g.journal_press(765, pt(20, h - 20), false);
        assert_eq!(g.quests_diary.detail_page, pages.len() - 2);
        g.journal_press(765, pt(230, h - 20), false);
        assert_eq!(g.quests_diary.detail_page, pages.len() - 1);
        g.quest_scroll(765, pt(30, 40), true);
        assert_eq!(g.quests_diary.detail_page, pages.len() - 2);
        assert_eq!(g.quests_diary.offset, 0);
        g.quest_press(30, 10);
        g.quest_press(20, TOP + ROW + 1);
        assert_eq!(g.quests_diary.selection, Some(21));
        assert_eq!(g.quests_diary.detail_page, 0);
        g.draw_journal(&mut screen, &mut font);
        let before = g.quests_diary.detail_page;
        g.quests_diary.open = true;
        g.quest_scroll(765, pt(30, 40), false);
        assert_eq!(g.quests_diary.detail_page, before);
    }
}

#[cfg(test)]
mod rag_bones_tests {
    use super::*;
    use crate::game::SessionEvent;
    use adventures::rag_and_bone_man as r;
    #[test]
    fn rag_bones_journal_independent_submissions_preparation_objectives_and_reset() {
        let mut game = GameState::new(None, "World".into(), "player".into());
        game.quests = vec![QuestView {
            quest: r::ID,
            stage: 1,
            name: r::QUEST.name.into(),
        }];
        game.quests_diary.selection = Some(r::ID);
        assert_eq!(game.objective().unwrap().id, r::MONSTERS[0].id);
        let v = r::View {
            submitted: 1,
            boiler: 3,
            pot: Some(2),
            remaining: 17,
        };
        game.handle_event(SessionEvent::RagAndBoneManView(v));
        assert_eq!(game.rag_and_bone_man_view, v);
        assert_eq!(game.objective().unwrap().id, 14006);
        assert_eq!(
            (game.objective().unwrap().x, game.objective().unwrap().y),
            (3360, 3505)
        );
        let text = game
            .notes(&game.quests[0])
            .into_iter()
            .map(|(_, s)| s)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("Goblin skull: delivered"));
        assert!(text.contains("Big frog leg: in boiler"));
        assert!(text.contains("2 QP"));
        game.rag_and_bone_man_view.boiler = 0;
        game.rag_and_bone_man_view.pot = None;
        assert_eq!(game.objective().unwrap().id, r::MONSTERS[1].id);
        game.inventory = vec![rs2009_protocol::packets::InvItemView {
            slot: 0,
            item_id: r::BONES[1].clean(),
            amount: 1,
            name: "Bear ribs".into(),
        }];
        assert_eq!(game.objective().unwrap().id, 3670);
        game.quests[0].stage = 100;
        assert!(game.objective().is_none());
        game.handle_event(SessionEvent::Disconnected("test".into()));
        assert_eq!(game.rag_and_bone_man_view, Default::default());
    }
}
