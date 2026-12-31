//! Misthalin quests (#87). The journal records discoveries as stages, so losing a
//! unique prop cannot strand a character. Hand-ins use replaceable supplies.
use super::*;

const GERTRUDE: u8 = 27;
const ICTHLARINS_LITTLE_HELPER: u8 = 209;
const RUNE_MYSTERIES: u8 = 5;
const GOBLIN_DIPLOMACY: u8 = 7;

#[rustfmt::skip]
pub(super) const QUESTS: &[Adventure] = &[
    quest(GERTRUDE, "Gertrude's Cat", 1, &[(COOKING, 1525)], &[(1555, 1), (1897, 1), (2003, 1)], &[
        talk(780, "Gertrude", 3150, 3413, "Ask Gertrude about the empty basket by her stove."),
        talk(781, "Shilop", 3221, 3434, "Pay Shilop 100 coins to reveal his secret hideout.").trade(&[(995, 100)], &[]),
        inspect(61600, "Doogle patch", 3152, 3404, "Rub doogle leaves into a sardine behind the house."),
        talk(2997, "Gertrude's cat", 3308, 3511, "Bring a bucket of milk to the hungry cat at the mill.").trade(&[(1927, 1)], &[(1925, 1)]),
        inspect(61601, "Mewing crate", 3305, 3505, "Trace the cries to a litter buried in the sawdust."),
        talk(2997, "Gertrude's cat", 3308, 3511, "Fluffs is still watching the crate. What does she need?")
            .puzzle(&["A second helping", "Her kittens beside her", "A collar"], 1),
        talk(780, "Gertrude", 3150, 3413, "Tell Gertrude how the family got home. Adopt a kitten."),
    ]),

    quest(28, "Lost City", 3, &[], &[(772, 1)], &[
        talk(650, "Warrior", 3148, 3205, "Find out why the adventurers are camped in the swamp."),
        inspect(61602, "Shaking tree", 3141, 3210, "Shake the tree with the tiny footprints at its roots."),
        talk(654, "Shamus", 3142, 3211, "Shamus speaks of a fairy door. Which wood opens it?")
            .puzzle(&["Willow", "Oak", "Dramen"], 2),
        talk(657, "Monk of Entrana", 3048, 3236, "Ask the monk where the island's cutting took root."),
        defeat(655, "Tree spirit", 3146, 3174, "Defeat the spirit guarding the dramen grove."),
        inspect(61603, "Dramen tree", 3147, 3174, "Cut a branch and carve it to fit the shed's latch."),
        inspect(61604, "Swamp shed", 3202, 3169, "Touch the carved wood to the shed door to see Zanaris."),
        talk(654, "Shamus", 3142, 3211, "Show Shamus the marks on the wood to finish the staff."),
    ]).gates(0, &[], &[(CRAFTING, 31), (WOODCUTTING, 36)]),

    quest(204, "Priest in Peril", 1, &[(PRAYER, 1406)], &[(2952, 1)], &[
        talk(648, "King Roald", 3222, 3473, "Ask King Roald why the temple bells have fallen silent."),
        inspect(61605, "Temple door", 3406, 3488, "Listen at the door. A voice asks me to kill the dog."),
        defeat(7711, "Temple guardian", 3405, 3484, "Kill the guardian by the temple well."),
        talk(648, "King Roald", 3222, 3473, "Report the guardian's death. Whose side was it on?")
            .puzzle(&["It protected the temple", "It served the invaders"], 0),
        defeat(1045, "Monk of Zamorak", 3413, 3489, "Recover the prison key from a monk inside the temple."),
        talk(7690, "Drezel", 3415, 3489, "Free Drezel and ask him to bless the well water."),
        inspect(61606, "Sealed coffin", 3412, 3486, "Douse the coffin with holy water to silence the vampire."),
        talk(7690, "Drezel", 3415, 3489, "Deliver 25 rune essence for the first half of the ward.").trade(&[(1436, 25)], &[]),
        talk(7690, "Drezel", 3415, 3489, "Deliver 25 more rune essence to seal the river ward.").trade(&[(1436, 25)], &[]),
    ]),

    quest(29, "The Digsite", 2, &[(MINING, 15300), (HERBLORE, 2000)], &[(2357, 2)], &[
        talk(618, "Examiner", 3362, 3344, "Ask the examiner how to qualify for a dig permit."),
        talk(646, "Curator Haig Halen", 3257, 3447, "Obtain a reference from the museum curator."),
        inspect(61607, "Practice trench", 3354, 3411, "Read the field notes. The upper layers are youngest."),
        talk(618, "Examiner", 3362, 3344, "First exam. Which undisturbed layer is oldest?")
            .puzzle(&["The top", "The bottom", "The middle"], 1),
        talk(618, "Examiner", 3362, 3344, "Second exam. What can lift dirt from a brittle cup?")
            .puzzle(&["A soft brush", "A pickaxe", "A chisel"], 0),
        talk(618, "Examiner", 3362, 3344, "Final exam. How can I preserve a find's context?")
            .puzzle(&["Polish it", "Discard its label", "Record its exact layer"], 2),
        inspect(61608, "Ancient trench", 3364, 3423, "Excavate the talisman among the temple foundations."),
        talk(619, "Archaeological expert", 3353, 3333, "Have the expert decipher the talisman's markings."),
        inspect(61609, "Buried altar", 3350, 3425, "Lift the loose paving stone and copy the tablet below."),
        talk(619, "Archaeological expert", 3353, 3333, "Bring the inscription to the expert for translation."),
    ]).gates(0, &[], &[(AGILITY, 10), (HERBLORE, 10), (THIEVING, 25)]),

    quest(30, "The Lost Tribe", 1, &[(MINING, 3000)], &[(2570, 1)], &[
        talk(2082, "Sigmund", 3210, 3220, "Investigate Sigmund's accusation against the goblins."),
        inspect(61610, "Broken cellar wall", 3211, 3215, "Clear the rubble. A brooch bears a goblin clan mark."),
        talk(2660, "Reldo", 3208, 3496, "Ask Reldo which clan left the brooch in Lumbridge."),
        inspect(61611, "Marked stones", 3224, 3206, "Follow the paired marks to a cave goblin scout."),
        talk(2084, "Mistag", 3225, 3206, "Mistag lowers his pick. How should I greet him?")
            .puzzle(&["Draw my weapon", "Bow in greeting", "Demand tribute"], 1),
        inspect(61612, "Hidden silverware", 3215, 3223, "Open Sigmund's hiding place and identify the silver."),
        talk(741, "Duke Horacio", 3213, 3221, "Expose the theft to the Duke and witness the treaty."),
    ]).gates(0, &[RUNE_MYSTERIES, GOBLIN_DIPLOMACY], &[(AGILITY, 13), (THIEVING, 13), (MINING, 17)]),

    quest(31, "Tears of Guthix", 1, &[(CRAFTING, 1000)], &[(4704, 1)], &[
        talk(2023, "Juna", 3251, 9518, "Offer Juna a story of my travels beneath the swamp."),
        inspect(61613, "Light shaft", 3253, 9517, "Angle the light from a lit bullseye lantern over the gap."),
        inspect(61614, "Magic stone seam", 3254, 9519, "Mine a blue stone and hollow out a smooth bowl."),
        talk(2023, "Juna", 3251, 9518, "Blue adds tears and green drains them. Which do I catch?")
            .puzzle(&["Green", "Both", "Blue"], 2),
        talk(2023, "Juna", 3251, 9518, "Show Juna the bowl and learn when I may return."),
    ]).gates(43, &[], &[(FIREMAKING, 49), (CRAFTING, 20), (MINING, 20)]),

    quest(32, "Family Crest", 1, &[], &[(778, 1)], &[
        talk(8171, "Dimintheis", 3280, 3403, "Ask why the shield in the Varrock house is bare."),
        talk(666, "Caleb", 2812, 3451, "Bring Caleb a cooked shrimp to sample for his feast.").trade(&[(315, 1)], &[]),
        talk(663, "Avan", 3290, 3290, "Avan wants a flawless setting. Which metal is needed?")
            .puzzle(&["Perfect gold", "Silver", "Bronze"], 0),
        inspect(61615, "Jeweller's bench", 3276, 3187, "Shape a perfect ring and necklace from Avan's ingot."),
        talk(663, "Avan", 3290, 3290, "Exchange the jewellery for the second piece of the crest."),
        talk(668, "Johnathon", 3279, 3490, "Hear where Johnathon lost his share to a demon."),
        defeat(667, "Chronozon", 3161, 3515, "Defeat Chronozon for the final piece of the crest."),
        talk(8171, "Dimintheis", 3280, 3403, "Restore the family crest and collect the gauntlets."),
    ]).gates(0, &[], &[(MINING, 40), (SMITHING, 40), (CRAFTING, 40), (MAGIC, 59)]),

    quest(33, "A Soul's Bane", 1, &[(HITPOINTS, 500), (DEFENCE, 500)], &[(995, 500)], &[
        talk(3638, "Launa", 3309, 3452, "Ask Launa about her son Tolna at the edge of the rift."),
        inspect(61616, "Rift anchor", 3310, 3450, "Secure a rope and peer through the opening."),
        defeat(61672, "Angry unicorn", 3313, 3450, "Overcome the first memory of Tolna's anger."),
        inspect(61617, "Dark hole", 3316, 3451, "Reach into the shadow to draw out the source of his fear."),
        defeat(61673, "Fear reaper", 3317, 3451, "Stand firm and defeat the fear reaper."),
        defeat(61674, "Confusion beast", 3318, 3454, "Strike the beast that casts a shadow among the illusions."),
        defeat(61675, "Hopeless creature", 3316, 3456, "Break the circle of despair around Tolna."),
        talk(61676, "Tolna", 3312, 3455, "Tolna has forgotten who waits for him. Remind him.")
            .puzzle(&["A temple guard", "His mother Launa", "An examiner"], 1),
        talk(3638, "Launa", 3309, 3452, "Bring Tolna out of the rift and reunite him with Launa."),
    ]),

    quest(34, "What Lies Below", 1, &[(RUNECRAFTING, 8000), (DEFENCE, 2000)], &[(11014, 1)], &[
        talk(5833, "Rat Burgiss", 3267, 3334, "Ask Rat Burgiss what the outlaws stole from his cart."),
        defeat(5842, "Outlaw", 3115, 3475, "Recover the scattered papers from the outlaw camp."),
        talk(5833, "Rat Burgiss", 3267, 3334, "Assemble the papers and collect a letter for Surok."),
        talk(5834, "Surok Magis", 3209, 3496, "Deliver the letter to Surok in the palace library."),
        inspect(61618, "Chaos inscription", 3289, 3466, "Channel 15 chaos runes into the wand at the statue.").trade(&[(562, 15)], &[]),
        talk(5834, "Surok Magis", 3209, 3496, "Hand over the wand and read Surok's sealed reply."),
        talk(546, "Zaff", 3203, 3433, "Zaff can break the spell. How do I call him to court?")
            .puzzle(&["Use the beacon ring", "Light a torch", "Break the wand"], 0),
        inspect(61619, "Palace beacon", 3221, 3474, "Signal Zaff to lift the spell controlling the king."),
        talk(5833, "Rat Burgiss", 3267, 3334, "Report Surok's capture and collect the beacon ring."),
    ]).gates(0, &[RUNE_MYSTERIES], &[(RUNECRAFTING, 35)]),

    quest(35, "Garden of Tranquility", 2, &[(FARMING, 5000)], &[(6465, 1), (6470, 1), (5283, 1), (5284, 1), (5285, 1), (5286, 1), (5293, 2), (5294, 2), (5295, 2)], &[
        talk(2581, "Queen Ellamaria", 3228, 3478, "Plan a surprise garden for King Roald with the Queen."),
        talk(3299, "Martin the Master Gardener", 3077, 3257, "Martin needs help with pests. How should I persuade him?")
            .puzzle(&["Threaten his crops", "Offer to weed his beds", "Demand his seeds"], 1),
        inspect(61620, "White tree shoot", 3203, 3502, "Take a cutting from the pale tree beside the palace."),
        inspect(61621, "Palace flower bed", 3230, 3479, "Set the roses around the new sapling and water the bed."),
        inspect(61622, "Falador statue", 2965, 3378, "Load the statue onto the Queen's waiting trolley."),
        inspect(61623, "Lumbridge statue", 3228, 3218, "Send the second statue north to the palace garden."),
        inspect(61624, "Garden plinths", 3229, 3482, "Place both statues to face the flowering white tree."),
        talk(648, "King Roald", 3222, 3473, "Invite the king to see the garden before the petals fall."),
        talk(2581, "Queen Ellamaria", 3228, 3478, "Return the trolley and hear what the king thought."),
    ]).gates(0, &[], &[(FARMING, 25)]),

    quest(36, "Rag and Bone Man", 1, &[(COOKING, 500), (PRAYER, 500)], &[], &[
        talk(3670, "Odd Old Man", 3360, 3505, "Ask the collector which bones are missing from his sack."),
        defeat(100, "Goblin", 3247, 3234, "Keep the skull of a goblin from east of Lumbridge."),
        defeat(5168, "Ram", 3207, 3260, "Collect a ram skull from the sheep pen."),
        defeat(87, "Giant rat", 3241, 3531, "Take a giant rat bone north of Varrock."),
        defeat(89, "Unicorn", 3289, 3349, "Find a unicorn bone south of Varrock."),
        defeat(106, "Black bear", 2968, 3480, "Collect bear ribs from the woods near Ice Mountain."),
        defeat(1828, "Giant frog", 3216, 3176, "Collect a big frog leg in Lumbridge Swamp."),
        defeat(78, "Giant bat", 3401, 3491, "Collect a giant bat wing on the road to the temple."),
        defeat(132, "Monkey", 2867, 3163, "Collect a monkey paw on Karamja."),
        inspect(61625, "Bone boiler", 3359, 3505, "Boil all eight specimens in vinegar at the collector's hut."),
        talk(3670, "Odd Old Man", 3360, 3505, "Deliver the clean specimens and listen to the sack."),
    ]),

    quest(37, "A Tail of Two Cats", 2, &[], &[(6543, 1), (6543, 1), (6544, 1)], &[
        talk(2655, "Unferth", 2916, 3558, "Help Unferth find Bob, his wandering cat."),
        inspect(61626, "Paw prints", 2920, 3556, "Trace Bob's paw prints to the road out of Burthorpe."),
        inspect(61627, "Catspeak charm", 3151, 3415, "Tune the amulet at Gertrude's house to hear Bob."),
        inspect(61628, "Bob's perch", 3161, 3417, "Listen to Bob tell Neite of a life before he had paws."),
        talk(2660, "Reldo", 3208, 3496, "Reldo names an archer. Whom does Bob remember being?")
            .puzzle(&["King Roald", "Robert the Strong", "Sir Prysin"], 1),
        inspect(61629, "Unferth's chores", 2915, 3558, "Tidy the house, feed the fire and tend the garden."),
        inspect(61630, "Bedside jug", 2916, 3559, "Leave fresh water for the patient while Bob is away."),
        talk(2655, "Unferth", 2916, 3558, "Give Bob's message to Unferth and return his spare key."),
    ]).gates(0, &[GERTRUDE, ICTHLARINS_LITTLE_HELPER], &[]),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn get(id: u8) -> &'static Adventure {
        QUESTS.iter().find(|q| q.id == id).unwrap()
    }

    #[test]
    fn misthalin_routes_have_distinct_start_points_and_valid_choices() {
        let mut starts = std::collections::HashSet::new();
        assert_eq!(QUESTS.len(), 12);
        for id in (27..=37).chain([204]) {
            let q = get(id);
            assert!(starts.insert(q.steps[0].id), "{}", q.name);
            assert_eq!(q.steps[0].kind, Kind::Talk);
            assert_eq!(q.steps.last().unwrap().kind, Kind::Talk);
            assert!(q.steps.len() < 100);
            for s in q.steps {
                assert!(!s.text.is_empty() && !s.label.is_empty());
                if !s.answers.is_empty() {
                    assert_eq!(s.kind, Kind::Talk);
                    assert!((2..=4).contains(&s.answers.len()));
                    assert!(s.correct < s.answers.len());
                }
                if s.kind == Kind::Inspect {
                    assert!((61600..61660).contains(&s.id));
                }
            }
        }
    }

    #[test]
    fn priest_in_peril_accepts_two_backpacks_of_essence() {
        let q = get(204);
        let batches: Vec<_> = q.steps.iter().filter(|s| !s.take.is_empty()).collect();
        assert_eq!(batches.len(), 2);
        for step in batches {
            assert_eq!(step.id, 7690);
            assert_eq!(step.take, [(1436, 25)]);
        }
        assert_eq!(q.items, [(2952, 1)]);
    }

    #[test]
    fn misthalin_rewards_match_the_journal_and_unlock_keys() {
        assert!(get(27).items.contains(&(1555, 1)));
        assert_eq!(get(28).items, [(772, 1)]);
        assert_eq!(get(29).xp, [(MINING, 15300), (HERBLORE, 2000)]);
        assert_eq!(get(30).requires, [5, 7]);
        assert_eq!(get(31).steps.last().unwrap().id, 2023);
        assert_eq!(get(32).items, [(778, 1)]);
        assert!(get(33).xp.contains(&(HITPOINTS, 500)));
        assert!(get(34).xp.contains(&(RUNECRAFTING, 8000)));
        assert_eq!(get(35).xp, [(FARMING, 5000)]);
        assert_eq!(
            get(36)
                .steps
                .iter()
                .filter(|s| s.kind == Kind::Defeat)
                .count(),
            8
        );
        assert_eq!(get(37).requires, [27, 209]);
        assert_eq!(
            get(37).items.iter().filter(|&&(id, _)| id == 6543).count(),
            2
        );
    }
}

#[cfg(test)]
mod actor_definition_tests {
    use super::*;

    #[test]
    fn named_quest_actors_use_revision_530_definitions() {
        // NPC configs and quest dialogue getIds at 2009Scape 88f3482.
        for (name, id) in [
            ("Gertrude", 780),
            ("Shamus", 654),
            ("Tree spirit", 655),
            ("King Roald", 648),
            ("Examiner", 618),
            ("Mistag", 2084),
            ("Dimintheis", 8171),
            ("Caleb", 666),
            ("Avan", 663),
            ("Johnathon", 668),
            ("Chronozon", 667),
            ("Launa", 3638),
            ("Queen Ellamaria", 2581),
            ("Odd Old Man", 3670),
            ("Unferth", 2655),
        ] {
            let steps: Vec<_> = QUESTS
                .iter()
                .flat_map(|quest| quest.steps)
                .filter(|step| step.label == name)
                .collect();
            assert!(!steps.is_empty(), "missing actor {name}");
            assert!(
                steps.iter().all(|step| step.id == id),
                "wrong actor definition for {name}"
            );
        }
    }
}
