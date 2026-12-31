//! Island and borderland quests. Remote interiors use surface objectives.
//! Keep 61700–61769 for scenery and 61770–61799 for native quest actors.
use super::*;

const PRIEST_IN_PERIL: u8 = 204;
const NATURE_SPIRIT: u8 = 40;
const HAUNTED_MINE: u8 = 42;
const BIOHAZARD: u8 = 50;
const WATERFALL: u8 = 51;
const REGICIDE: u8 = 205;
const GRAND_TREE: u8 = 200;
const GNOME_VILLAGE: u8 = 201;

// Keep reports and follow-up dialogue on the same NPC and tile.
const fn trufitus(text: &'static str) -> Step {
    talk(740, "Trufitus", 2808, 3086, text)
}
const fn kangai(text: &'static str) -> Step {
    talk(846, "Kangai Mau", 2787, 3184, text)
}
const fn drezel(text: &'static str) -> Step {
    talk(7707, "Drezel", 3439, 3486, text)
}
const fn doctor(text: &'static str) -> Step {
    talk(61770, "Dr Fenkenstrain", 3548, 3553, text)
}
const fn zealot(text: &'static str) -> Step {
    talk(61771, "Zealot", 3442, 3238, text)
}
const fn brundt(text: &'static str) -> Step {
    talk(1294, "Brundt the Chieftain", 2658, 3673, text)
}
const fn larrissa(text: &'static str) -> Step {
    talk(61776, "Larrissa", 2509, 3635, text)
}
const fn larry(text: &'static str) -> Step {
    talk(5424, "Larry", 2594, 3269, text)
}
const fn lathas(text: &'static str) -> Step {
    talk(364, "King Lathas", 2577, 3298, text)
}
const fn islwyn(text: &'static str) -> Step {
    talk(61781, "Islwyn", 2214, 3156, text)
}
const fn narnode(text: &'static str) -> Step {
    talk(670, "King Narnode Shareen", 2465, 3496, text)
}

const fn garkor(text: &'static str) -> Step {
    talk(61789, "Garkor", 2804, 2764, text)
}
const fn zooknock(text: &'static str) -> Step {
    talk(61790, "Zooknock", 2765, 2701, text)
}
const fn awowogei(text: &'static str) -> Step {
    talk(61792, "King Awowogei", 2800, 2761, text)
}

#[rustfmt::skip]
pub(super) const QUESTS: &[Adventure] = &[
    quest(38, "Jungle Potion", 1, &[(HERBLORE, 775)], &[], &[
        trufitus("Help me restore the village brew. Start with the vine by the marsh."),
        inspect(61700, "Marshy jungle vine", 2762, 3074, "Clean a sprig of snake weed from between the tangled roots.").trade(&[], &[(1526, 1)]),
        trufitus("Good. Now look for ardrigal beneath the palms by the harpies.").trade(&[(1526, 1)], &[]),
        inspect(61701, "Palm tree", 2925, 3113, "Shake the palm and collect ardrigal before the swarm returns.").trade(&[], &[(1528, 1)]),
        trufitus("Sito foil likes warm soil. Look near the burnt patch south of here.").trade(&[(1528, 1)], &[]),
        inspect(61702, "Scorched earth", 2784, 3046, "Dig a sito foil root out of the warm ash and brush it clean.").trade(&[], &[(1530, 1)]),
        trufitus("Volencia moss grows on rocks in the old mine to the east.").trade(&[(1530, 1)], &[]),
        inspect(61703, "Mossy rock", 2854, 3035, "Peel volencia moss from the shaded side of the rock.").trade(&[], &[(1532, 1)]),
        trufitus("Rogue's purse is last. It clings to the wall at the cave mouth.").trade(&[(1532, 1)], &[]),
        inspect(61704, "Fungus-covered wall", 2829, 3119, "Cut a bunch of rogue's purse from the cave wall.").trade(&[], &[(1534, 1)]),
        trufitus("Five herbs and a little patience. Come and see the colour of this brew!").trade(&[(1534, 1)], &[]),
    ]),
    quest(39, "Tribal Totem", 1, &[(THIEVING, 1_775)], &[], &[
        kangai("Handelmort has our totem in his Ardougne mansion. Find a way inside."),
        inspect(61705, "Mansion guide", 2643, 3323, "Lord Handelmort's middle name is Kurt. Someone underlined it twice."),
        talk(844, "Wizard Cromperty", 2683, 3323, "My parcel goes wherever the depot sends it. Check the address labels."),
        inspect(61706, "Depot crates", 2645, 3275, "Swap the labels so the wizard's parcel goes to the mansion."),
        talk(844, "Wizard Cromperty", 2683, 3323, "The crate is in place. Which name did the guide underline?")
            .puzzle(&["Karl", "Kurt", "Kirk", "Kyle"], 1),
        inspect(61707, "Mansion stairs", 2649, 3323, "Lift the stair runner and wedge the pressure plate before climbing."),
        inspect(61708, "Display cabinet", 2648, 3327, "Retrieve the totem and wrap it in the spare packing cloth.").trade(&[], &[(1857, 1)]),
        kangai("The carving is back where it belongs. Tonight we celebrate.").trade(&[(1857, 1)], &[]),
    ]).gates(0, &[], &[(THIEVING, 21)]),
    quest(NATURE_SPIRIT, "Nature Spirit", 2, &[(CRAFTING, 3_000), (HITPOINTS, 2_000), (DEFENCE, 2_000)], &[], &[
        drezel("Food spoils on the swamp road. Find the hermit Filliman at his grotto."),
        inspect(61709, "Grotto bridge", 3440, 3336, "Under a washing bowl lies a mirror, still bright despite the mud."),
        talk(61772, "Filliman Tarlock", 3441, 3338, "I cast no reflection! Read my diary. There must be a way to help."),
        inspect(61710, "Hermit's journal", 3445, 3337, "A spirit needs a gift of nature, a blessing of faith and a willing soul."),
        drezel("Take my blessing. Use it to coax new life from a rotting log."),
        inspect(61711, "Rotting swamp log", 3447, 3401, "Cast bloom and pluck a fresh mushroom from the bark."),
        inspect(61712, "Three stone pedestals", 3437, 3335, "Place the fungus and blessing on two stones. Stand on the last one."),
        talk(1051, "Nature Spirit", 3443, 3333, "I'll bless the sickle. Fill the pouch and draw a ghast into the light."),
        defeat(1052, "Ghast", 3420, 3442, "The first ghast dissolves. A second stirs southeast of the road."),
        defeat(1052, "Ghast", 3429, 3436, "The second ghast falls. Look east for the last of the three."),
        defeat(1052, "Ghast", 3439, 3437, "The last ghast vanishes and the mist lifts from the path."),
        drezel("The swamp road is safe again. You can travel south through Morytania."),
    ]).gates(0, &[PRIEST_IN_PERIL], &[]),
    quest(41, "Creature of Fenkenstrain", 2, &[(THIEVING, 1_000)], &[], &[
        talk(61773, "Town crier", 3495, 3495, "Read the doctor's notice in Canifis. His last assistant has vanished."),
        doctor("My patient needs a new conductor. Start with the notes in the library."),
        inspect(61713, "Castle bookcase", 3551, 3558, "Two books hide halves of a bronze star. Fit the halves together."),
        inspect(61714, "Star-shaped grave", 3577, 3528, "Fit the star into the tomb. The gardener points out three old graves."),
        inspect(61715, "Burial ground", 3540, 3503, "Follow the gardener's map and recover the missing remains."),
        inspect(61716, "Tavern specimen jar", 3498, 3474, "The preserved brain has a label bearing the name of Lord Rologarth."),
        inspect(61717, "Lightning conductor", 3544, 3558, "Join the rods. Lightning strikes and footsteps echo overhead."),
        talk(61774, "Lord Rologarth", 3552, 3552, "The doctor stole my castle. Slip the ring of charos from his pocket."),
        doctor("My keys are still here. Wait, where did I put that ring?"),
    ]).gates(0, &[NATURE_SPIRIT], &[(CRAFTING, 20), (THIEVING, 25)]),
    quest(HAUNTED_MINE, "Haunted Mine", 2, &[(STRENGTH, 22_000)], &[(4081, 1)], &[
        zealot("Something haunts the mine. Borrow my key and find a shard of salve."),
        inspect(61718, "Abandoned cart", 3441, 3231, "Climb over the stalled cart and follow the rails to a patch of fungus."),
        inspect(61719, "Glowing fungus", 3435, 3224, "Load a glowing fungus into the little cart before crossing the water."),
        inspect(61720, "Track diagram", 3431, 3227, "The cart must turn west, then south. The east spur ends in deep water."),
        zealot("Which route should I set at the two junctions?")
            .puzzle(&["East then south", "West then north", "West then south"], 2),
        inspect(61721, "Flooded lift", 3428, 3218, "Turn the valve with the key. The cart arrives with your light intact."),
        defeat(61775, "Treus Dayth", 3435, 3214, "Defeat the spirit guarding the crystal mine."),
        inspect(61722, "Salve outcrop", 3438, 3212, "Chip a bright shard from the vein and thread it onto a cord."),
        zealot("Keep the amulet. Its light belongs with someone willing to face the dead."),
    ]).gates(0, &[NATURE_SPIRIT], &[(AGILITY, 15), (CRAFTING, 35)]),
    quest(43, "Lair of Tarn Razorlor", 0, &[(SLAYER, 5_000)], &[(10588, 1)], &[
        talk(61777, "Odovacar", 3451, 3230, "Tarn has sealed his study beyond the old mine. Mind the floor traps."),
        inspect(61723, "Pressure plates", 3456, 3226, "Cross on the worn edges of the flags and disarm the swinging logs."),
        defeat(5413, "Possessed pickaxe", 3458, 3222, "Destroy the pickaxe blocking the winch."),
        inspect(61724, "Rusty winch", 3463, 3218, "Lower the bridge into the lair. The guard dog wakes."),
        defeat(61778, "Terror dog", 3466, 3214, "Defeat the terror dog outside Tarn's chamber."),
        defeat(61779, "Tarn Razorlor", 3470, 3213, "Defeat Tarn in his mutated form."),
        defeat(61780, "Undead Tarn", 3473, 3214, "Lay Tarn's second form to rest."),
        inspect(61725, "Tarn's diary", 3475, 3216, "Read the last page and copy the enchantment for a salve amulet."),
        talk(61777, "Odovacar", 3451, 3230, "The diary shows how to bind the spell. Take this enchanted amulet."),
    ]).gates(0, &[HAUNTED_MINE], &[(SLAYER, 40)]),
    quest(44, "The Fremennik Trials", 3, &[(STRENGTH, 2812), (DEFENCE, 2812),
        (ATTACK, 2812), (HITPOINTS, 2812), (FISHING, 2812), (THIEVING, 2812),
        (AGILITY, 2812), (CRAFTING, 2812), (FLETCHING, 2812), (WOODCUTTING, 2812)], &[], &[
        brundt("Earn seven votes from our council. Start with Olaf by the longhall."),
        talk(1269, "Olaf the Bard", 2672, 3683, "An axe, a branch and a little wool will make a lyre. Can you play it?"),
        inspect(61757, "Woodcutter's block", 2677, 3660, "Borrow the woodcutter's axe. Look southeast for a tree with a long curved branch."),
        inspect(61726, "Swaying tree", 2720, 3623, "Use the axe to cut the branch and shape it into a lyre.").trade(&[], &[(3688, 1)]),
        talk(1270, "Lalli", 2770, 3624, "Your stone soup smells delicious. Take this fleece for the strings.").trade(&[], &[(3693, 1)]),
        inspect(61727, "Sea altar", 2640, 3572, "String the lyre and bless it at the altar overlooking the sea.").trade(&[(3688, 1), (3693, 1)], &[(3690, 1)]),
        talk(1269, "Olaf the Bard", 2672, 3683, "Your ballad fills the hall. That's one vote. Try Manni next.").trade(&[(3690, 1)], &[]),
        talk(1286, "Manni the Reveller", 2656, 3676, "A drinking contest! Pick up a keg of beer at the bar."),
        inspect(61758, "Longhall bar", 2662, 3679, "Take a keg of strong beer. Your opponent is watching every move."),
        inspect(61728, "Longhall kegs", 2661, 3675, "A small diversion lets you swap your keg for the low-alcohol beer.").trade(&[], &[(3712, 1)]),
        talk(1286, "Manni the Reveller", 2656, 3676, "You can still stand? Take my vote and a seat.").trade(&[(3712, 1)], &[]),
        talk(1281, "Sigli the Huntsman", 2661, 3651, "Track the Draugen by its icy footprints. Trap it with this talisman."),
        defeat(61782, "The Draugen", 2709, 3638, "Defeat the Draugen and catch its spirit."),
        talk(1281, "Sigli the Huntsman", 2661, 3651, "A cold talisman means a successful hunt. You have my vote."),
        talk(1282, "Sigmund the Merchant", 2640, 3681, "Trade a weather forecast for a fishing map, then the map for a flower."),
        inspect(61759, "Harbourmaster's chart", 2630, 3689, "Deliver the forecast. The harbourmaster circles the best fishing grounds on the map."),
        inspect(61729, "Harbour stalls", 2634, 3692, "Trade the map for a flower. The fisher wraps it in sailcloth."),
        talk(1282, "Sigmund the Merchant", 2640, 3681, "An exotic flower! A fair exchange for my vote."),
        talk(1283, "Swensen the Navigator", 2647, 3660, "The first three letters of my name mark the route. Which way?")
            .puzzle(&["South, west, east", "South, west, north", "South, east, west"], 0),
        talk(1289, "Thorvald the Warrior", 2667, 3692, "Face Koschei in the ring. My vote goes to anyone brave enough to win."),
        defeat(61783, "Koschei", 2665, 3696, "Win Thorvald's trial in the ring."),
        talk(1288, "Peer the Seer", 2634, 3667, "I pass through every door yet touch no hinge. At noon I shrink. What am I?")
            .puzzle(&["A key", "A shadow", "A wave"], 1),
        brundt("Seven votes! Pull up a chair. You have a place among the Fremennik."),
    ]).with_xp_tenths(4),
    quest(45, "Horror from the Deep", 2, &[(RANGED, 4662), (MAGIC, 4662), (STRENGTH, 4662)], &[], &[
        larrissa("The lighthouse is dark. Mend the bridge and find out what kept Jossik."),
        inspect(61730, "Broken bridge", 2515, 3628, "Secure the loose boards and follow the footprints to the lighthouse."),
        inspect(61731, "Lighthouse manual", 2508, 3641, "The manual says to clean the lens, fill the lamp, then light the wick."),
        larrissa("What comes between cleaning the lens and lighting the wick?")
            .puzzle(&["Seal the hatch", "Fill the lamp", "Ring the bell"], 1),
        inspect(61732, "Beacon lamp", 2510, 3645, "Light the beacon. A heavy thump comes from beneath the tower."),
        inspect(61733, "Strange wall", 2513, 3642, "Fit the four elemental runes into the slots and slide the wall aside."),
        defeat(1338, "Dagannoth", 2515, 3645, "Protect the injured keeper from the first dagannoth."),
        defeat(61784, "Dagannoth Mother", 2517, 3648, "Defeat the mother and recover the rusty casket."),
        larrissa("Jossik is safe! Choose a damaged prayer book from his casket."),
    ]).gates(0, &[], &[(AGILITY, 35)]).choose_item(&[(3839, 1), (3841, 1), (3843, 1)]),
    quest(46, "Cold War", 1, &[], &[(10595, 1)], &[
        larry("Those penguins are drilling in formation. Help me watch them up north."),
        inspect(61734, "Observation post", 2681, 3734, "Set up a hide on the ice. A penguin taps twice, pauses, then taps once."),
        larry("What signal did the sentry use?")
            .puzzle(&["One, then two", "Three together", "Two, then one"], 2),
        inspect(61735, "Clockwork bench", 2601, 3266, "Build a penguin disguise around the clockwork and test its flippers."),
        inspect(61736, "Zoo penguin gate", 2593, 3271, "Try the signal in the disguise. The sentry directs you to the farm."),
        talk(5423, "Penguin agent", 3212, 3263, "Our rehearsal is by the frozen shore. Bring your best marching feet."),
        inspect(61737, "Ice training course", 2672, 3740, "Slide under the barrier, cross the ice and salute the drill leader."),
        inspect(61738, "KGP headquarters", 2667, 3746, "Copy the invasion plans from the map behind the music stand."),
        larry("A penguin army! Keep the clockwork suit. We may need your help again."),
    ]).gates(0, &[], &[(AGILITY, 30), (CRAFTING, 30), (CONSTRUCTION, 34), (HUNTER, 10), (THIEVING, 15)]),
    quest(REGICIDE, "Regicide", 3, &[(AGILITY, 13_750)], &[(995, 15_000)], &[
        lathas("A report from the western pass names Tyras. Find the elven tracker."),
        inspect(61739, "Western pass", 2436, 3314, "Follow the ranger's trail through the pass to the edge of Tirannwn."),
        talk(1199, "Elf Tracker", 2262, 3151, "Look for a snapped twig followed by two broken reeds. Avoid the wires."),
        inspect(61740, "Broken reeds", 2237, 3157, "Identify the hidden path to the camp. A catapult points at the tents."),
        inspect(61741, "Tar swamp", 2185, 3131, "Collect tar for the elven incendiary and seal the barrel."),
        inspect(61745, "Distilling notes", 2192, 3144, "The upper dial is red, the lower blue. The red needle points west."),
        talk(367, "Chemist", 2935, 3210, "Which way does the upper needle point in the drawing?")
            .puzzle(&["North", "West", "East"], 1),
        inspect(61746, "Fractional still", 2930, 3211, "Distil the tar and pass the barrel to the chemist for sealing."),
        talk(1199, "Elf Tracker", 2262, 3151, "The guard wants his supper. Leave a rabbit by the fire and he'll move."),
        inspect(61747, "Camp fire", 2167, 3124, "Roast the rabbit. The guard follows his nose away from the catapult."),
        inspect(61742, "Camp catapult", 2162, 3122, "Launch the barrel into the command tent and recover the royal seal."),
        lathas("The seal is proof enough. Ships may now carry you to Port Tyras."),
    ]).gates(0, &[BIOHAZARD], &[(AGILITY, 56)]),
    quest(47, "Roving Elves", 1, &[(STRENGTH, 10_000)], &[], &[
        islwyn("My grandfather's tomb was disturbed. Ask Eluned how we can restore it."),
        talk(61785, "Eluned", 2209, 3156, "A consecration seed can heal the tomb. Seek it near the waterfall."),
        inspect(61743, "Glarial's tomb", 2557, 3445, "Press the pebble into the door. A guardian rises from the moss."),
        defeat(61786, "Moss guardian", 2559, 3445, "Defeat the tomb guardian and recover the seed."),
        talk(61785, "Eluned", 2209, 3156, "I can enchant the seed. Plant it beside the tomb, where light falls."),
        inspect(61744, "Waterfall burial chamber", 2513, 3470, "Plant the seed. A shoot twists through the crack in the stone."),
        islwyn("The roots will guard her rest. Choose a crystal bow or shield."),
    ]).gates(0, &[REGICIDE, WATERFALL], &[]).choose_item(&[(4212, 1), (4224, 1)]),
    quest(48, "Monkey Madness", 3, &[], &[], &[
        narnode("My 10th Squad never came home from Karamja. Find Caranock at the shipyard."),
        talk(1427, "G.L.O. Caranock", 2957, 3025, "We lost sight of their gliders in the storm. Send word to the king."),
        narnode("Take these orders to Daero at the hangar. He's organising a search flight."),
        talk(61787, "Daero", 2476, 3482, "The glider panel is locked. Look for the maintenance sketch by the wing."),
        inspect(61748, "Hangar panel", 2476, 3484, "Slide the wing beneath the cloud. The tail belongs just behind the wing."),
        talk(61787, "Daero", 2476, 3482, "Which piece goes behind the wing?")
            .puzzle(&["The tail", "The cloud", "The pilot"], 0),
        talk(61788, "Waydar", 2479, 3483, "Use the hangar glider to reach Crash Island. Lumdo has a boat there."),
        talk(61793, "Lumdo", 2895, 2722, "Take the boat to Ape Atoll. Our men went north towards the archers."),
        inspect(61749, "Archer checkpoint", 2728, 2760, "Arrows rain down. The guards haul you towards the prison."),
        inspect(61750, "Prison lock", 2771, 2794, "Pick the lock while the guards change shifts and slip out past the wall."),
        garkor("We need an interpreter. Get a set of dentures and a mould from the store."),
        inspect(61751, "Storehouse crates", 2765, 2765, "Find the dentures in a crate. A second crate conceals a trapdoor.").trade(&[], &[(4006, 1)]),
        inspect(61752, "Storehouse trapdoor", 2768, 2765, "Recover the monkey amulet mould and head for the southern tunnel.").trade(&[], &[(4020, 1)]),
        zooknock("I've enchanted a gold bar with the dentures. Cast it in the temple fire.").trade(&[(4006, 1)], &[(4007, 1)]),
        inspect(61753, "Temple flame", 2793, 2792, "Pour the gold into the mould and string the amulet. You hear a child call.").trade(&[(4007, 1), (4020, 1)], &[]),
        talk(1452, "Monkey Child", 2743, 2796, "Uncle! I've got a toy for you if you bring me a bunch of bananas."),
        inspect(61754, "Banana grove", 2746, 2798, "Gather bananas while the aunt is away. Leave the fruit by the fence."),
        talk(1452, "Monkey Child", 2743, 2796, "Thanks! Here's my monkey talisman. Don't let Auntie see it.").trade(&[], &[(4023, 1)]),
        inspect(61755, "Tunnel remains", 2762, 2703, "Collect monkey bones from the tunnel and carry them to Zooknock."),
        zooknock("Hold this greegree and you'll look like a monkey. Kruk can take you to the king.").trade(&[(4023, 1)], &[]),
        talk(61791, "Kruk", 2729, 2765, "Another envoy? Follow me to the throne and mind your manners."),
        awowogei("Before I consider an alliance, rescue our captive from Ardougne Zoo."),
        talk(1469, "Monkey minder", 2595, 3277, "A monkey out of its cage! Back in you go, before anyone sees you."),
        talk(1463, "Monkey", 2600, 3276, "You speak my language! Hide me in your pack when the keeper looks away."),
        talk(1469, "Monkey minder", 2595, 3277, "How did a human get in there? Out you come."),
        awowogei("My subject is home. The alliance has my blessing. Go tell your captain."),
        garkor("Caranock and Waydar set a trap for us! Use this sigil to join the squad.").trade(&[], &[(4035, 1)]),
        inspect(61756, "10th squad rally point", 2808, 2724, "Raise the sigil and form a circle around the jungle demon.").trade(&[(4035, 1)], &[]),
        defeat(61794, "Jungle demon", 2810, 2726, "The demon falls and the squad breaks formation. Report to Garkor."),
        garkor("We all made it. Return by boat and glider and tell Narnode what happened."),
        narnode("Every soldier accounted for! You can now wield a dragon scimitar."),
    ]).gates(0, &[GRAND_TREE, GNOME_VILLAGE], &[]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn route(id: u8) -> &'static Adventure {
        QUESTS.iter().find(|q| q.id == id).unwrap()
    }

    #[test]
    fn island_journal_rewards_and_cross_region_requirements() {
        for (id, points) in (38..=48).zip([1, 1, 2, 2, 2, 0, 3, 2, 1, 1, 3]) {
            assert_eq!(route(id).qp, points, "{}", route(id).name);
        }
        assert_eq!(route(38).xp, &[(HERBLORE, 775)]);
        assert_eq!(route(39).xp, &[(THIEVING, 1775)]);
        assert_eq!(
            route(40).xp,
            &[(CRAFTING, 3000), (HITPOINTS, 2000), (DEFENCE, 2000)]
        );
        assert_eq!(route(42).xp, &[(STRENGTH, 22_000)]);
        assert_eq!(route(43).xp, &[(SLAYER, 5_000)]);
        assert_eq!(route(47).xp, &[(STRENGTH, 10_000)]);
        assert_eq!(route(40).requires, &[PRIEST_IN_PERIL]);
        assert_eq!(route(41).xp, &[(THIEVING, 1000)]);
        assert_eq!(route(42).items, &[(4081, 1)]);
        assert_eq!(route(43).requires, &[HAUNTED_MINE]);
        assert_eq!(route(43).items, &[(10588, 1)]);
        assert_eq!(route(45).item_choice, &[(3839, 1), (3841, 1), (3843, 1)]);
        assert_eq!(route(46).items, &[(10595, 1)]);
        assert_eq!(route(REGICIDE).requires, &[BIOHAZARD]);
        assert_eq!(route(REGICIDE).qp, 3);
        assert_eq!(route(REGICIDE).xp, &[(AGILITY, 13750)]);
        assert_eq!(route(REGICIDE).items, &[(995, 15000)]);
        assert_eq!(route(47).requires, &[REGICIDE, WATERFALL]);
        assert_eq!(route(47).item_choice, &[(4212, 1), (4224, 1)]);
        assert_eq!(route(48).requires, &[GRAND_TREE, GNOME_VILLAGE]);
    }

    #[test]
    fn island_scenery_puzzles_and_hand_ins_are_playable_in_journal_order() {
        let mut sites = BTreeSet::new();
        let mut tiles = BTreeSet::new();
        for q in QUESTS {
            assert!(q.steps.len() < 100);
            assert_eq!(q.steps[0].kind, Kind::Talk);
            let last = q.steps.last().unwrap();
            assert_eq!(last.kind, Kind::Talk);
            assert!(last.answers.is_empty());
            let mut pack = BTreeSet::new();
            for step in q.steps {
                if step.kind == Kind::Inspect {
                    assert!((61700..61770).contains(&step.id));
                    assert!(sites.insert(step.id) && tiles.insert((step.x, step.y)));
                }
                if !step.answers.is_empty() {
                    assert_eq!(step.kind, Kind::Talk);
                    assert!((2..=4).contains(&step.answers.len()));
                    assert!(step.correct < step.answers.len());
                }
                for item in step.take {
                    assert!(pack.remove(item), "{} missing {item:?}", q.name);
                }
                for item in step.give {
                    assert!(pack.insert(*item));
                }
            }
            assert!(pack.is_empty(), "{} has unclaimed quest items", q.name);
        }
        let herbs: Vec<_> = route(38)
            .steps
            .iter()
            .flat_map(|s| s.take.iter().copied())
            .collect();
        assert_eq!(
            herbs,
            [(1526, 1), (1528, 1), (1530, 1), (1532, 1), (1534, 1)]
        );
        assert_eq!(route(39).steps.last().unwrap().take, &[(1857, 1)]);
    }

    #[test]
    fn island_fights_and_monkey_rescue_follow_the_story() {
        let fights = |id| {
            route(id)
                .steps
                .iter()
                .filter(|s| s.kind == Kind::Defeat)
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(fights(43), [5413, 61778, 61779, 61780]);
        assert_eq!(fights(44), [61782, 61783]);
        assert_eq!(fights(45), [1338, 61784]);
        let steps = route(48).steps;
        assert_eq!(steps[6].label, "Waydar");
        assert_eq!(steps[7].label, "Lumdo");
        let visit: Vec<_> = steps[21..=25].iter().map(|s| s.id).collect();
        assert_eq!(visit, [61792, 1469, 1463, 1469, 61792]);
        assert_eq!(fights(48), [61794]);
        assert_eq!(steps.last().unwrap().id, 670);
    }
}
