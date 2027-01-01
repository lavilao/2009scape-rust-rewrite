//! The Dig Site, source stages from 2009Scape 88f3482. Geometry caveats in docs/quests/digsite.md.
use super::*;
pub const ID: u8 = 29;
#[rustfmt::skip]
pub const ACTORS: &[(Step,u8)] = &[
    (talk(618,"Examiner",3364,3342,"Qualify, then sit the three Earth Sciences exams."),0),
    (talk(4566,"Examiner",3360,3343,"Qualify, then sit the three Earth Sciences exams."),0),
    (talk(4567,"Examiner",3364,3339,"Qualify, then sit the three Earth Sciences exams."),0),
    (talk(646,"Curator Haig Halen",3257,3447,"Have the unstamped letter approved."),0),
    (talk(615,"Student in green",3363,3397,"Recover his animal skull from a workman; ask for each exam's notes."),0),
    (talk(617,"Student in purple",3348,3424,"Find her teddy in a bush; bring an opal for the final notes."),0),
    (talk(616,"Student in orange",3370,3416,"Pan for his special cup; ask for each exam's notes."),0),
    (talk(613,"Digsite workman",3370,3387,"Pickpocket tools and the skull; present the expert's invitation."),0),
    (talk(613,"Digsite workman",3362,3416,"Pickpocket tools and the skull; present the expert's invitation."),0),
    (talk(620,"Panning guide",3376,3377,"Bring a cup of tea for permission to pan."),0),
    (talk(619,"Archaeological expert",3355,3333,"Identify finds and the chemicals, then present the stone tablet."),0),
    (talk(614,"Doug Deeping",3351,9820,"Ask how to move the blocked passage; obtain his chest key."),0),
    (talk(614,"Doug Deeping",3351,9756,"Doug remains in the excavated cavern."),0),
];
// Non-transport anchors are verified against selected original map placements.
// Winches/ropes retain the script-endpoint adaptation pending a source/cache conflict.
// See docs/validation-digsite-map-anchors.md for aliases and remaining geometry limits.
#[rustfmt::skip]
pub const OBJECTS: &[(Step,u8)] = &[
    (inspect(2358,"Urn-side bush",3357,3372,"Search for the purple student's teddy."),0),
    (inspect(2363,"Panning point",3379,3377,"Use an empty panning tray after giving the guide tea."),0),
    (inspect(17303,"Exam Centre cupboard",3354,3332,"Search for a specimen jar."),0),
    (inspect(35223,"Tool cupboard",3355,3337,"Search for a rock pick."),0),
    (inspect(2376,"Level 3 soil",3353,3408,"Excavate with a trowel and specimen brush after the final exam."),0),
    (inspect(2377,"Level 1 soil",3361,3406,"Level 1 training excavation."),0),
    (inspect(2378,"Level 2 soil",3356,3426,"Level 2 excavation."),0),
    (inspect(2375,"Specimen tray",3353,3386,"A specimen jar is required to sift for charcoal."),0),
    (inspect(2350,"Northeast winch",3370,3427,"Tie a rope, then descend with the workman's permission."),0),
    (inspect(2351,"West winch",3354,3417,"Tie a second rope, then descend with permission."),0),
    (inspect(2352,"Northeast shaft rope",3369,9827,"Climb to the surface."),0),
    (inspect(2353,"West shaft rope",3352,9818,"Climb to the surface."),0),
    (inspect(2362,"Blocked brickwork",3378,9824,"Investigate, apply chemical compound, then ignite with a tinderbox."),0),
    (inspect(2361,"Locked chemical chest",3374,3378,"Unlock with Doug's chest key and search for chemical powder."),0),
    (inspect(17296,"Sealed barrel",3364,3378,"Lever the lid with a trowel, then fill an empty vial."),0),
    (inspect(35224,"Chemistry bookcase",3366,3334,"Read how nitrate, nitroglycerin, charcoal and arcenia root form an explosive."),0),
    (inspect(17367,"Stone tablet",3373,9746,"Recover the tablet from the exposed Zaros altar."),0),
    (inspect(2352,"Northeast shaft rope",3369,9763,"Climb to the surface."),0),
    (inspect(2353,"West shaft rope",3352,9753,"Climb to the surface."),0),
];
pub const GROUND: &[(u16, u16, u16)] = &[
    (677, 3369, 3378),
    (708, 3363, 9831),
    (708, 3370, 9826),
    (708, 3368, 9770),
    (708, 3364, 9764),
];
#[rustfmt::skip]
const STEPS: &[Step] = &[
    ACTORS[0].0, ACTORS[3].0,
    talk(618,"Examiner",3364,3342,"Return the sealed letter of recommendation to the examiner."),
    talk(615,"Students / first exam",3363,3397,"Recover the skull, teddy and cup. Learn all three notes and answer the first exam."),
    talk(618,"Second Earth Sciences exam",3364,3342,"Ask all three students for new notes, then answer the second exam."),
    talk(617,"Final Earth Sciences exam",3348,3424,"Learn the green and orange notes; give the purple student an opal. Take the final exam."),
    inspect(2376,"Level 3 soil",3353,3408,"Excavate an ancient talisman with a trowel and brush, then show it to the archaeological expert."),
    talk(613,"Digsite workman",3370,3387,"Give the workman the expert's invitation letter."),
    OBJECTS[8].0,
    talk(614,"Doug Deeping",3351,9820,"Ask Doug for the chest key. Identify the powder and liquid; make and apply the explosive."),
    inspect(2362,"Coated brickwork",3378,9824,"Ignite the coated bricks with a tinderbox."),
    inspect(17367,"Zaros altar",3373,9746,"Recover the stone tablet and show it to the archaeological expert."),
];
pub const QUEST: Adventure = quest(
    ID,
    "The Digsite",
    2,
    &[(MINING, 15300), (HERBLORE, 2000)],
    &[(2357, 2)],
    STEPS,
)
.gates(0, &[], &[(AGILITY, 10), (HERBLORE, 10), (THIEVING, 25)]);
/// Each exam uses source option order, with the unlocked answer in place of its
/// deliberately wrong alternative. Wording is summarized for native menus.
pub const QUESTIONS: [&str; 9] = [
    "What is Earth Sciences?",
    "Who may use a digsite?",
    "What are the safety rules?",
    "How are samples transported?",
    "How are finds handled?",
    "How is a rock pick used?",
    "How are samples prepared?",
    "How is a specimen brush used?",
    "How are bones handled?",
];
pub const ANSWERS: [[&str; 3]; 9] = [
    [
        "Study the earth, its contents and history.",
        "Study planets and world history.",
        "Combine archaeology and vegetarianism.",
    ],
    [
        "Magic users and miners.",
        "Professors, students and workmen only.",
        "Anyone with the appropriate Earth Sciences exam.",
    ],
    [
        "Heat resistant clothes only.",
        "Wear gloves and boots; use proper tools.",
        "Keep tools away from the site.",
    ],
    [
        "Grind samples in acid.",
        "Give samples to a monkey.",
        "Keep rough samples in sealed containers.",
    ],
    [
        "Handle finds carefully.",
        "Give every find to workmen.",
        "Drop finds on the floor.",
    ],
    [
        "Strike flat with force.",
        "Handle carefully; strike the cleaving point.",
        "Keep tools away from the site.",
    ],
    [
        "Clean samples; carry only in specimen jars.",
        "Catalogue samples; carry by hand.",
        "Spread samples with banana.",
    ],
    [
        "Brush carefully and slowly with short strokes.",
        "Dip the brush in glue.",
        "Brush quickly with force.",
    ],
    [
        "Never remove bones from the site.",
        "Grind bones for minerals.",
        "Handle carefully; keep away from other samples.",
    ],
];
pub const CORRECT: [u8; 9] = [0, 2, 1, 2, 0, 1, 0, 0, 2];
// Green = bit 0, purple = bit 1, orange = bit 2.
pub const TEACHERS: [u8; 9] = [0, 2, 1, 2, 1, 0, 1, 0, 2];
pub const ITEMS: &[(u16, &str)] = &[
    (669, "Specimen jar"),
    (670, "Specimen brush"),
    (671, "Animal skull"),
    (672, "Special cup"),
    (673, "Teddy"),
    (675, "Rock pick"),
    (676, "Trowel"),
    (677, "Panning tray"),
    (679, "Full panning tray"),
    (681, "Ancient talisman"),
    (682, "Unstamped letter"),
    (683, "Sealed letter"),
    (691, "Level 1 certificate"),
    (692, "Level 2 certificate"),
    (693, "Level 3 certificate"),
    (696, "Invitation letter"),
    (699, "Stone tablet"),
    (700, "Chemical powder"),
    (701, "Ammonium nitrate"),
    (702, "Unidentified liquid"),
    (703, "Nitroglycerin"),
    (704, "Ground charcoal"),
    (705, "Mixed chemicals (nitrate)"),
    (706, "Mixed chemicals (charcoal)"),
    (707, "Chemical compound"),
    (708, "Arcenia root"),
    (709, "Chest key"),
    (711, "Book on chemicals"),
    (712, "Cup of tea"),
    (973, "Charcoal"),
];
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digsite_source_catalog() {
        assert_eq!(QUEST.steps.len(), 12);
        assert_eq!(QUEST.qp, 2);
        assert_eq!(QUEST.xp, &[(MINING, 15300), (HERBLORE, 2000)]);
        assert_eq!(QUEST.items, &[(2357, 2)]);
        assert_eq!(CORRECT, [0, 2, 1, 2, 0, 1, 0, 0, 2]);
        assert!(ACTORS
            .iter()
            .any(|(s, _)| s.id == 618 && (s.x, s.y) == (3364, 3342)));
        assert!(OBJECTS.iter().all(|(s, _)| s.id < 60000));
    }
}
