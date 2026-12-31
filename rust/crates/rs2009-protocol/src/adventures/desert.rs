//! Native desert routes. Keep save IDs in sync with the existing travel and
//! spellbook gates. IDs 61540–61569 are scenery, 61570–61589 are actors
//! absent from the supplied spawn table. Every stop is on the surface.
use super::*;

const GOLEM: u8 = 207;
const TOURIST: u8 = 208;
const HELPER: u8 = 209;
const SHADOW: u8 = 25;
const TREASURE: u8 = 212;
const CURSE: u8 = 26;
const DEMON_SLAYER: u8 = 15;
const DIAMONDS: Items = &[(4672, 1), (4670, 1), (4671, 1), (4673, 1)];

#[rustfmt::skip]
pub(super) const QUESTS: &[Adventure] = &[
    quest(GOLEM, "The Golem", 1, &[(CRAFTING, 1000), (THIEVING, 1000)], &[], &[
        talk(61570, "Clay golem", 3489, 3090, "A cracked sentry keeps marching into a wall. Ask why."),
        inspect(61540, "Damp clay bed", 3471, 3106, "Press river clay into the gaps in the sentry's hands."),
        inspect(61541, "Varmen's satchel", 3483, 3096, "Read Varmen's notes. The last demon fell before dawn.")
            .trade(&[], &[(4616, 1)]),
        talk(61570, "Clay golem", 3489, 3090, "The demon is dead. Which order can the sentry finish?")
            .puzzle(&["Guard the wall", "End the patrol", "Hunt the demon"], 1),
        inspect(61542, "Ink-stained desk", 3494, 3088, "Copy the order from the notes onto a clay programme.")
            .trade(&[(4616, 1)], &[(4624, 1)]),
        talk(61570, "Clay golem", 3489, 3090, "Fit the new programme. The sentry sits down to rest.")
            .trade(&[(4624, 1)], &[]),
    ]).gates(0, &[], &[(CRAFTING, 20), (THIEVING, 25)]),

    quest(TOURIST, "The Tourist Trap", 2, &[], &[(4611, 1)], &[
        talk(61571, "Irena", 3301, 3112, "Irena's daughter Ana followed a cart south. Find her."),
        inspect(61543, "Broken wheel", 3295, 3066, "Follow a trail of red ore to the mining camp."),
        defeat(830, "Mercenary Captain", 3271, 3028, "Defeat the captain barring the camp entrance."),
        talk(841, "Mine cart driver", 3288, 3022, "The guard counts heads. Where can a passenger hide?")
            .puzzle(&["On the driver's seat", "On the roof", "In a barrel"], 2),
        talk(61572, "Ana", 3296, 3017, "Arrange a signal with Ana. Two taps mean all clear."),
        inspect(61544, "Ventilated barrel", 3291, 3020, "Tap twice and help Ana into the barrel.")
            .trade(&[], &[(1842, 1)]),
        talk(841, "Mine cart driver", 3288, 3022, "Load Ana's barrel onto the last cart for Shantay Pass.")
            .trade(&[(1842, 1)], &[]),
        talk(61571, "Irena", 3301, 3112, "Reunite Ana with Irena and choose your first lesson."),
        talk(61571, "Irena", 3301, 3112, "Choose a second lesson. You may practice the same skill again."),
    ]).gates(0, &[], &[(FLETCHING, 10), (SMITHING, 20)])
        .choose_xp(2, &[(FLETCHING, 4650), (AGILITY, 4650), (SMITHING, 4650), (THIEVING, 4650)]),

    quest(HELPER, "Icthlarin's Little Helper", 2,
        &[(AGILITY, 4000), (WOODCUTTING, 4000), (THIEVING, 4500)], &[(1561, 1), (4677, 1)], &[
        talk(61573, "Wanderer", 3304, 2846, "Ask why a stray cat keeps clawing at a sealed jar."),
        talk(3029, "Ghaslor the Elder", 3422, 2937, "Read the jar's seal with Ghaslor. It belongs to a priest."),
        talk(3044, "Shiratti the Custodian", 3428, 2928, "Shiratti found cloth by the pyramid. Look for a paw print."),
        inspect(61545, "Burial cloth", 3314, 2857, "A jackal guards the dead. A snake coils around the lid."),
        talk(3123, "Simon Templeton", 3344, 2827, "Simon saw the jar leave a tomb. Who guards the dead?")
            .puzzle(&["The jackal", "The snake", "The scarab"], 0),
        inspect(61546, "Jackal shrine", 3301, 2824, "Return the stolen jar. Sand shifts under the paws."),
        defeat(1958, "Mummy", 3295, 2820, "Stop the disturbed mummy from reaching the city gate."),
        talk(61574, "High Priest", 3290, 2816, "Tell the priest what the cat found and accept its care."),
    ]),

    quest(SHADOW, "Shadow of the Storm", 1, &[], &[(6746, 1)], &[
        talk(61575, "Father Reen", 3272, 3157, "Investigate a second shadow at the ruins of Uzer."),
        inspect(61547, "Silverlight shrine", 3276, 3154, "Check Silverlight at the shrine before setting out.")
            .trade(&[], &[(2402, 1)]),
        talk(61576, "Denath", 3481, 3091, "Learn Denath's chant. It calls rain, wind, then sand."),
        inspect(61548, "Scorched sigil", 3490, 3084, "Read the seal. Reverse the chant to bind the demon."),
        talk(61576, "Denath", 3481, 3091, "What order reverses the summoning?")
            .puzzle(&["Rain, wind, sand", "Sand, wind, rain", "Wind, sand, rain"], 1),
        defeat(61577, "Agrith-Naar", 3494, 3083, "Defeat Agrith-Naar inside the broken circle."),
        talk(61575, "Father Reen", 3272, 3157, "Bring Silverlight in your pack to temper it into Darklight.")
            .trade(&[(2402, 1)], &[]),
    ]).gates(0, &[GOLEM, DEMON_SLAYER], &[])
        .choose_xp(1, &[(ATTACK, 10000), (STRENGTH, 10000), (DEFENCE, 10000), (RANGED, 10000)]),

    quest(TREASURE, "Desert Treasure", 3, &[(MAGIC, 20000)], &[(4657, 1)], &[
        talk(1918, "Archaeologist", 3180, 3043, "Trace the four missing stones on a Bedabin rubbing."),
        talk(833, "Bedabin Nomad", 3167, 3033, "Match the rubbing to a mirror on the trail to Eblis."),
        talk(61578, "Eblis", 3211, 2958, "The first seal is warm and leaves soot. Which stone?")
            .puzzle(&["Ice", "Blood", "Smoke", "Shadow"], 2),
        defeat(61579, "Fareed", 3228, 2979, "Quench Fareed's fire at the smoking well."),
        inspect(61549, "Scorched well", 3229, 2979, "Lift the smoke diamond from the cold ashes.")
            .trade(&[], &[(4672, 1)]),
        defeat(61580, "Dessous", 3252, 2959, "Defeat Dessous by the red sandstone tomb."),
        inspect(61550, "Red sandstone tomb", 3253, 2959, "Unhook the blood diamond from the tomb clasp.")
            .trade(&[], &[(4670, 1)]),
        defeat(61581, "Kamil", 3264, 2932, "Break Kamil's hold on the frozen spring."),
        inspect(61551, "Frozen spring", 3265, 2932, "Catch the ice diamond as the spring thaws.")
            .trade(&[], &[(4671, 1)]),
        defeat(61582, "Damis", 3249, 2906, "Defeat Damis in the pyramid's shadow."),
        inspect(61552, "Sunless plinth", 3250, 2906, "Take the shadow diamond from behind the plinth.")
            .trade(&[], &[(4673, 1)]),
        inspect(61553, "Four sockets", 3234, 2899, "Set all four diamonds in the pyramid seal.")
            .trade(DIAMONDS, &[]),
        talk(61583, "Azzanadra", 3231, 2899, "Ask the freed prisoner how to use the ancient altar."),
    ]).gates(0, &[TOURIST], &[(MAGIC, 50), (THIEVING, 53), (FIREMAKING, 50)]),

    quest(CURSE, "Curse of Zaros", 0, &[],
        &[(6106, 1), (6107, 1), (6108, 1), (6109, 1), (6110, 1), (6111, 1)], &[
        talk(61584, "Valdez", 3230, 2903, "Valdez saw a god's staff stolen. Follow its trail."),
        talk(61585, "Rennard", 3218, 2925, "Rennard traded the staff for a promise of protection."),
        talk(61586, "Kharrim", 3205, 2941, "Kharrim carried it to a general called Zamorak."),
        talk(61587, "Lennissa", 3195, 2962, "Lennissa tried to warn Zaros. Who had the staff?")
            .puzzle(&["Zamorak", "Valdez", "Zaros"], 0),
        talk(61588, "Dhalak", 3178, 2974, "Dhalak hid the plot under a spell of silence."),
        talk(61589, "Viggora", 3165, 2982, "Viggora tells how Zaros fell and cursed the witnesses."),
    ]).gates(0, &[TREASURE], &[]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn desert_routes_supply_every_required_item_in_order() {
        assert_eq!(QUESTS.len(), 6);
        let mut completed = vec![DEMON_SLAYER];
        for route in QUESTS {
            assert!(route.requires.iter().all(|id| completed.contains(id)));
            assert!(!completed.contains(&route.id));
            assert_eq!(route.steps.first().unwrap().kind, Kind::Talk);
            assert_eq!(route.steps.last().unwrap().kind, Kind::Talk);
            let mut pack = BTreeMap::<u16, u32>::new();
            for step in route.steps {
                if !step.answers.is_empty() {
                    assert_eq!(step.kind, Kind::Talk);
                    assert!((2..=4).contains(&step.answers.len()));
                    assert!(step.correct < step.answers.len());
                }
                for &(item, amount) in step.take {
                    let count = pack.entry(item).or_default();
                    assert!(*count >= amount, "{} needs {item}", step.label);
                    *count -= amount;
                }
                for &(item, amount) in step.give {
                    *pack.entry(item).or_default() += amount;
                }
            }
            assert!(pack.values().all(|&count| count == 0));
            completed.push(route.id);
        }
    }

    #[test]
    fn desert_unlocks_and_rewards_match_their_save_ids() {
        let route = |id| QUESTS.iter().find(|q| q.id == id).unwrap();
        assert_eq!(route(207).xp, &[(CRAFTING, 1000), (THIEVING, 1000)]);
        let tourist = route(208);
        let lessons = [
            (FLETCHING, 4650),
            (AGILITY, 4650),
            (SMITHING, 4650),
            (THIEVING, 4650),
        ];
        assert!(tourist.lessons_at(6).is_empty());
        assert_eq!(tourist.lessons_at(7), &lessons);
        assert_eq!(tourist.lessons_at(8), &lessons);
        assert!(tourist.lessons_at(100).is_empty());
        assert_eq!(route(25).lesson_count, 1);
        assert_eq!(route(208).items, &[(4611, 1)]);
        assert!(route(209).items.contains(&(1561, 1)));
        assert_eq!(route(25).steps.last().unwrap().take, &[(2402, 1)]);
        assert_eq!(route(25).items, &[(6746, 1)]);
        let treasure = route(212);
        assert_eq!(treasure.qp, 3);
        let stones: Vec<_> = treasure
            .steps
            .iter()
            .flat_map(|step| step.give.iter().copied())
            .collect();
        assert_eq!(stones, [(4672, 1), (4670, 1), (4671, 1), (4673, 1)]);
        assert_eq!(treasure.steps[treasure.steps.len() - 2].take, stones);
        assert_eq!(route(26).requires, &[212]);
    }
}
