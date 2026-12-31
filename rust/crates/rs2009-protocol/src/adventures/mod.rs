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
    pub items: Items,
    pub min_qp: u16,
    pub requires: &'static [u8],
    pub skills: &'static [(usize, u8)],
    pub steps: &'static [Step],
    /// Optional final dialogue choice of one XP reward, e.g. Tourist Trap.
    pub xp_choice: Xp,
    /// Optional final dialogue choice of one item, e.g. Roving Elves.
    pub item_choice: Items,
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
        items,
        steps,
        min_qp: 0,
        requires: &[],
        skills: &[],
        xp_choice: &[],
        item_choice: &[],
    }
}
impl Adventure {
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
    pub const fn choose_xp(self, xp_choice: Xp) -> Self {
        Self { xp_choice, ..self }
    }
    pub const fn choose_item(self, item_choice: Items) -> Self {
        Self {
            item_choice,
            ..self
        }
    }
}
mod items;
pub mod routes;
pub use items::{item_label, ITEMS};
mod asgarnia;
mod desert;
mod islands;
mod kandarin;
mod misthalin;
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
