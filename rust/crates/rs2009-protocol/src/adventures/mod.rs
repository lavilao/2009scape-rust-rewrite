//! Shared regional quest definitions. A saved stage is the index of the next
//! objective. Only the server advances stages or exchanges inventory items.
use crate::packets::skill_id::*;

pub type Items = &'static [(u16, u32)];
pub type Xp = &'static [(usize, u32)];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Talk,
    Inspect,
    Defeat,
}
#[derive(Clone, Copy)]
pub struct Step {
    pub kind: Kind,
    pub id: u16,
    pub label: &'static str,
    pub x: u16,
    pub y: u16,
    pub text: &'static str,
    pub take: Items,
    pub give: Items,
    /// Correct answer is a zero-based offset. Wrong answers never consume items.
    pub answers: &'static [&'static str],
    pub correct: usize,
}
pub const fn talk(id: u16, label: &'static str, x: u16, y: u16, text: &'static str) -> Step {
    Step {
        kind: Kind::Talk,
        id,
        label,
        x,
        y,
        text,
        take: &[],
        give: &[],
        answers: &[],
        correct: 0,
    }
}
pub const fn inspect(id: u16, label: &'static str, x: u16, y: u16, text: &'static str) -> Step {
    Step {
        kind: Kind::Inspect,
        ..talk(id, label, x, y, text)
    }
}
pub const fn defeat(id: u16, label: &'static str, x: u16, y: u16, text: &'static str) -> Step {
    Step {
        kind: Kind::Defeat,
        ..talk(id, label, x, y, text)
    }
}
impl Step {
    pub const fn trade(self, take: Items, give: Items) -> Self {
        Self { take, give, ..self }
    }
    pub const fn puzzle(self, answers: &'static [&'static str], correct: usize) -> Self {
        Self {
            answers,
            correct,
            ..self
        }
    }
}
pub struct Adventure {
    pub id: u8,
    pub name: &'static str,
    pub qp: u16,
    pub xp: Xp,
    /// Fractional tenth added to each completion XP reward before the world multiplier.
    pub xp_tenths: u8,
    pub items: Items,
    pub min_qp: u16,
    pub requires: &'static [u8],
    pub skills: &'static [(usize, u8)],
    pub steps: &'static [Step],
    /// Final dialogue steps giving one XP choice each. Their stage numbers
    /// persist independently, so a player can pause between lessons.
    pub lesson_count: usize,
    pub xp_choice: Xp,
    /// Optional final dialogue choice of one item, e.g. Roving Elves.
    pub item_choice: Items,
    /// One server-selected completion reward. Entries have equal native weights.
    pub random_items: Items,
}
pub const fn quest(
    id: u8,
    name: &'static str,
    qp: u16,
    xp: Xp,
    items: Items,
    steps: &'static [Step],
) -> Adventure {
    Adventure {
        id,
        name,
        qp,
        xp,
        xp_tenths: 0,
        items,
        steps,
        min_qp: 0,
        requires: &[],
        skills: &[],
        lesson_count: 0,
        xp_choice: &[],
        item_choice: &[],
        random_items: &[],
    }
}
impl Adventure {
    pub const fn with_xp_tenths(self, xp_tenths: u8) -> Self {
        assert!(xp_tenths < 10);
        Self { xp_tenths, ..self }
    }
    pub fn base_xp(&self, xp: u32) -> f64 {
        xp as f64 + self.xp_tenths as f64 / 10.0
    }
    pub const fn gates(
        self,
        min_qp: u16,
        requires: &'static [u8],
        skills: &'static [(usize, u8)],
    ) -> Self {
        Self {
            min_qp,
            requires,
            skills,
            ..self
        }
    }
    pub const fn choose_xp(self, lesson_count: usize, xp_choice: Xp) -> Self {
        assert!(lesson_count > 0 && lesson_count <= self.steps.len() && !xp_choice.is_empty());
        Self {
            lesson_count,
            xp_choice,
            ..self
        }
    }
    pub fn lessons_at(&self, stage: usize) -> Xp {
        if (self.steps.len() - self.lesson_count..self.steps.len()).contains(&stage) {
            self.xp_choice
        } else {
            &[]
        }
    }
    pub const fn choose_item(self, item_choice: Items) -> Self {
        assert!(self.random_items.is_empty());
        Self {
            item_choice,
            ..self
        }
    }
    pub const fn random_item(self, random_items: Items) -> Self {
        assert!(!random_items.is_empty() && self.item_choice.is_empty());
        Self {
            random_items,
            ..self
        }
    }
}
mod items;
pub mod routes;
pub use items::{item_label, ITEMS};
mod asgarnia;
pub mod barbarian_training;
pub mod curse_of_zaros;
pub mod death_plateau;
mod desert;
pub mod digsite;
pub mod family_crest;
pub mod gertrude;
pub mod golem;
pub mod heroes;
mod islands;
pub mod jungle_potion;
mod kandarin;
pub mod lost_city;
mod misthalin;
pub mod nature_spirit;
pub mod priest_in_peril;
pub mod rag_and_bone_man;
pub mod recruitment_drive;
pub mod tears_of_guthix;
pub mod tribal_totem;
pub mod troll_stronghold;
pub mod witch_house;
pub fn all() -> impl Iterator<Item = &'static Adventure> {
    [
        asgarnia::QUESTS,
        desert::QUESTS,
        misthalin::QUESTS,
        islands::QUESTS,
        kandarin::QUESTS,
    ]
    .into_iter()
    .flatten()
}
pub fn find(id: u8) -> Option<&'static Adventure> {
    all().find(|q| q.id == id)
}
type SiteIndex = std::collections::HashMap<u16, &'static Step>;
fn index(objects: bool) -> SiteIndex {
    all()
        .flat_map(|q| q.steps)
        .chain(
            death_plateau::ACTORS
                .iter()
                .chain(death_plateau::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            witch_house::ACTORS
                .iter()
                .chain(witch_house::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            recruitment_drive::ACTORS
                .iter()
                .chain(recruitment_drive::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(recruitment_drive::EXTRA_OBJECTS.iter())
        .chain(
            troll_stronghold::ACTORS
                .iter()
                .chain(troll_stronghold::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(heroes::ACTORS.iter().chain(heroes::OBJECTS).map(|(s, _)| s))
        .chain(
            lost_city::ACTORS
                .iter()
                .chain(lost_city::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain([&lost_city::SPIRIT])
        .chain(
            family_crest::ACTORS
                .iter()
                .chain(family_crest::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            jungle_potion::ACTORS
                .iter()
                .chain(jungle_potion::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            barbarian_training::ACTORS
                .iter()
                .chain(barbarian_training::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            rag_and_bone_man::ACTORS
                .iter()
                .chain(rag_and_bone_man::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain([&family_crest::DEMON])
        .chain(golem::ACTORS.iter().chain(golem::OBJECTS).map(|(s, _)| s))
        .chain(
            digsite::ACTORS
                .iter()
                .chain(digsite::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            tribal_totem::ACTORS
                .iter()
                .chain(tribal_totem::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            curse_of_zaros::ACTORS
                .iter()
                .chain(curse_of_zaros::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            nature_spirit::ACTORS
                .iter()
                .chain(nature_spirit::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain([&nature_spirit::REVEALED])
        .chain(nature_spirit::TRANSFORMS.iter())
        .chain(
            tears_of_guthix::ACTORS
                .iter()
                .chain(tears_of_guthix::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            priest_in_peril::ACTORS
                .iter()
                .chain(priest_in_peril::OBJECTS)
                .map(|(s, _)| s),
        )
        .chain(
            gertrude::ACTORS
                .iter()
                .chain(gertrude::OBJECTS)
                .map(|(s, _)| s),
        )
        .filter(|s| (s.kind == Kind::Inspect) == objects)
        .map(|s| (s.id, s))
        .collect()
}
pub fn actor(id: u16) -> Option<&'static Step> {
    static NPCS: std::sync::LazyLock<SiteIndex> = std::sync::LazyLock::new(|| index(false));
    NPCS.get(&id).copied()
}
pub fn scenery(id: u16) -> Option<&'static Step> {
    static OBJECTS: std::sync::LazyLock<SiteIndex> = std::sync::LazyLock::new(|| index(true));
    OBJECTS.get(&id).copied()
}
