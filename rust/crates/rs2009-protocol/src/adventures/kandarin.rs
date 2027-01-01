//! Kandarin's surface routes. Quest stages retain each investigation, repair
//! and puzzle result. Reusable equipment is granted through the inventory.
use super::*;

// These save keys also gate the travel network and standard spellbook.
const GRAND_TREE: u8 = 200;
const VILLAGE: u8 = 201;
const PLAGUE: u8 = 210;
const WATCHTOWER: u8 = 211;
const BIOHAZARD: u8 = 50;
const WATERFALL: u8 = 51;
const MERLIN: u8 = 52;
const FISHING_CONTEST: u8 = 53;
const IKOV: u8 = 61;
const WORKSHOP: u8 = 65;
const WORKSHOP_II: u8 = 66;
const ZOGRE: u8 = 67;
const BARBARIAN: u8 = 68;
const CHOMPY: u8 = 69;
const FIGHT_ARENA: u8 = 70;
const GUTHIX: u8 = 71;

// Non-stackable rewards need one entry per inventory slot.
const GUTHIX_LAMP: (u16, u32) = (62250, 1);
const GUTHIX_REWARDS: Items = &[
    GUTHIX_LAMP,
    GUTHIX_LAMP,
    GUTHIX_LAMP,
    GUTHIX_LAMP,
    (14525, 1),
    (14527, 1),
    (14533, 1),
    // The unfinished upstream quest lists this amount on its reward screen.
    (995, 5000),
];

#[rustfmt::skip]
pub(super) const QUESTS: &[Adventure] = &[
    quest(PLAGUE, "Plague City", 1, &[(MINING, 2425)], &[(1506, 1), (1505, 1)], &[
        talk(61900, "Edmond", 2569, 3335, "My daughter Elena went to tend the sick across the wall. Help me dig under it."),
        inspect(61800, "Soft earth", 2565, 3333, "The wet soil gives way. A pipe leads towards the old hospital."),
        inspect(61801, "Drain grate", 2548, 3327, "A torn sleeve catches on the grate. The stitching bears a nurse's mark."),
        talk(373, "Nurse Sarah", 2516, 3274, "Elena was taken to the house with a black cross. Find a warrant from the clerk."),
        talk(713, "Clerk", 2526, 3319, "Which mark goes on this warrant?")
            .puzzle(&["A blue star", "A black cross", "A red hand"], 1),
        inspect(61802, "Locked cellar", 2530, 3271, "The warrant opens the cellar. You break Elena's shackles."),
        talk(61901, "Elena", 2531, 3271, "I saw no signs of plague. I'll take a sample home. Tell my father I'm safe."),
        talk(61900, "Edmond", 2569, 3335, "Elena is home! Take this mask and my notes on teleporting to Ardougne."),
    ]),
    quest(BIOHAZARD, "Biohazard", 3, &[(THIEVING, 1250)], &[], &[
        talk(61901, "Elena", 2591, 3336, "The mourners seized my equipment. Find the crate with the cracked lens."),
        inspect(61803, "Confiscated crate", 2542, 3286, "Beneath the uniforms you find the lens and a sealed sample."),
        inspect(61804, "Laundry cart", 2544, 3304, "You hide the equipment among the linen and slip past the checkpoint."),
        talk(367, "Chemist", 2935, 3210, "Heat a drop beside clean water. Contamination leaves a dark ring."),
        inspect(61805, "Sample burner", 2937, 3211, "Both drops disappear. The two glass slides remain spotless."),
        talk(61901, "Elena", 2591, 3336, "What did the slides show?")
            .puzzle(&["No contamination", "Only water was infected", "Both were infected"], 0),
        talk(364, "King Lathas", 2577, 3298, "You found our secret. The quarantine is a cover for closing the western road."),
    ]).gates(0, &[PLAGUE], &[]),
    quest(WATERFALL, "Waterfall Quest", 1, &[(ATTACK, 13750), (STRENGTH, 13750)],
        &[(1601, 1), (1601, 1), (2357, 1), (2357, 1), (299, 40)], &[
        talk(61902, "Almera", 2521, 3495, "My son rode a raft into the rapids. Find him before the next surge."),
        inspect(61806, "Torn raft", 2516, 3482, "A wet rope stretches across the shallows to a ledge."),
        talk(61903, "Hudon", 2514, 3477, "I can climb out. There's a carving here about a pebble and an elven queen."),
        inspect(61807, "Glarial's tomb", 2557, 3444, "A pebble fits the hollow. You recover an amulet and an urn."),
        inspect(61808, "Three pillars", 2512, 3465, "Read the relief from the river upwards. Water, stone and air hold the arch."),
        talk(61903, "Hudon", 2514, 3477, "Which element belongs on the middle pillar?")
            .puzzle(&["Water", "Air", "Stone"], 2),
        inspect(61809, "Waterfall chalice", 2511, 3463, "You pour the urn into the chalice. The flood subsides."),
        talk(61902, "Almera", 2521, 3495, "Hudon got home dry for once. Share the treasure he left on the bank."),
    ]),
    quest(VILLAGE, "Tree Gnome Village", 2, &[(ATTACK, 11450)],
        &[(589, 1)], &[
        talk(469, "King Bolren", 2542, 3169, "Our spirit tree has lost its orbs. Join Commander Montai at the front."),
        talk(470, "Commander Montai", 2519, 3212, "Bring six logs to shore up the defences. Then ask our scouts about the ballista.")
            .trade(&[(1511, 6)], &[]),
        talk(483, "Tracker gnome 3", 2501, 3234, "The near wall is four lengths away. The last shot fell two lengths short."),
        talk(482, "Tracker gnome 2", 2524, 3258, "The last shot flew two lengths. What range reaches the wall?")
            .puzzle(&["Two", "Four", "Six"], 1),
        inspect(61810, "Gnome ballista", 2511, 3224, "The bolt opens a breach. A glint betrays the first orb."),
        defeat(477, "Khazard warlord", 2455, 3301, "The warlord drops the remaining orbs as his troops flee."),
        talk(469, "King Bolren", 2542, 3169, "The orbs are back in the roots. Our spirit trees will carry you now."),
    ]),
    quest(GRAND_TREE, "The Grand Tree", 5, &[(ATTACK, 18400), (AGILITY, 7900), (MAGIC, 2150)], &[], &[
        talk(670, "King Narnode Shareen", 2465, 3496, "The Grand Tree is wilting. Bring a strip of bark to Hazelmere."),
        inspect(61811, "Withered root", 2460, 3491, "A strip of bark peels away. Black grit has worked into the grain."),
        talk(61904, "Hazelmere", 2677, 3087, "Daconia stone kills a tree. Someone signed for a shipment in Glough's name."),
        inspect(61812, "Glough's ledger", 2478, 3463, "The ledger lists a crate of stone under a false shipment of apples."),
        talk(670, "King Narnode Shareen", 2465, 3496, "Which delivery do I stop?")
            .puzzle(&["Apples", "Grain", "Timber"], 0),
        defeat(677, "Black demon", 2461, 3484, "The demon guarding Glough's cache falls."),
        inspect(61813, "Root cache", 2462, 3484, "You prise the daconia stone out of the trunk. New sap wells up."),
        talk(670, "King Narnode Shareen", 2465, 3496, "Our pilots have orders to carry you wherever the gliders fly."),
    ]).gates(0, &[], &[(AGILITY, 25)]),
    quest(MERLIN, "Merlin's Crystal", 6, &[], &[(35, 1)], &[
        talk(251, "King Arthur", 2761, 3512, "Merlin is trapped in crystal. Seek the cause at Keep Le Faye."),
        defeat(247, "Sir Mordred", 2769, 3402, "Mordred yields the key to his mother's study."),
        inspect(61814, "Morgan's grimoire", 2771, 3401, "The ink says a sword freely given can split the crystal."),
        talk(61905, "Lady of the Lake", 2758, 3447, "An empty-handed stranger asks for bread. What would you do?")
            .puzzle(&["Ask for gold", "Offer my loaf", "Call the guard"], 1),
        inspect(61815, "Summoning circle", 2780, 3515, "You speak the binding words. The seal on Merlin's prison fades."),
        inspect(61816, "Crystal prison", 2768, 3518, "Excalibur breaks the crystal and Merlin steps into the daylight."),
        talk(251, "King Arthur", 2761, 3512, "Merlin has his freedom. Keep the sword that won it."),
    ]),
    quest(FISHING_CONTEST, "Fishing Contest", 1, &[(FISHING, 2437)], &[], &[
        talk(61906, "Mountain Dwarf", 2818, 3483, "Win the Hemenster trophy for us. Grandpa Jack knows every spot on the shore."),
        talk(230, "Grandpa Jack", 2649, 3454, "The biggest carp feed beside the pipe. The pale angler there hates garlic."),
        inspect(61817, "Garlic basket", 2646, 3451, "You rub a bruised clove along the pipe. The pale angler moves away."),
        talk(61907, "Bonzo", 2643, 3441, "Where do you want to fish?")
            .puzzle(&["The reeds", "The jetty", "The pipe"], 2),
        inspect(61818, "Contest peg", 2638, 3446, "You land a huge carp. The judges engrave the dwarves' names on the trophy."),
        talk(61906, "Mountain Dwarf", 2818, 3483, "That cup will have pride of place in the hall!"),
    ]).gates(0, &[], &[(FISHING, 10)]),
    quest(WATCHTOWER, "Watchtower", 4, &[(MAGIC, 15250)], &[(995, 5000)], &[
        talk(872, "Watchtower Wizard", 2547, 3117, "Four stolen crystals powered Yanille's shield. Check the tracks below the tower."),
        inspect(61819, "Ogre tracks", 2546, 3108, "A blue crystal lies in a footprint. The trail curves south."),
        talk(878, "Colonel Radick", 2534, 3092, "We found a green crystal in a sack. A red one went with the ogre patrol."),
        defeat(858, "Ogre guard", 2550, 3032, "The guard drops the red crystal and a map to the quarry."),
        inspect(61820, "Quarry seam", 2545, 3038, "You mine the yellow crystal out of the chalk."),
        talk(872, "Watchtower Wizard", 2547, 3117, "Which crystal did you find in the footprint?")
            .puzzle(&["Blue", "Red", "Green", "Yellow"], 0),
        inspect(61821, "Shield generator", 2548, 3116, "The crystals hum together and the shield rises over Yanille."),
        talk(872, "Watchtower Wizard", 2547, 3117, "Your spellbook now has a route back to the Watchtower."),
    ]).gates(0, &[], &[(MAGIC, 15), (THIEVING, 15), (AGILITY, 25), (HERBLORE, 14), (MINING, 40)]),
    quest(54, "Clock Tower", 1, &[], &[(995, 500)], &[
        talk(223, "Brother Kojo", 2569, 3250, "The clock lost its four cogs. Start in the rat run."),
        inspect(61822, "Rat run", 2563, 3249, "You lure the rats away and roll the white cog out of their nest."),
        inspect(61823, "Ogre storeroom", 2576, 3241, "The red cog serves as a table. You leave a barrel in its place."),
        inspect(61824, "Cooling trough", 2572, 3255, "You quench the black cog in water and spot a blue one down the well."),
        inspect(61825, "Tower well", 2566, 3260, "The bucket raises the blue cog. Its hub is stamped with a bell."),
        talk(223, "Brother Kojo", 2569, 3250, "Which cog drives the bell?")
            .puzzle(&["Red", "White", "Blue", "Black"], 2),
        inspect(61826, "Clock mechanism", 2567, 3251, "Each cog fits its spindle. The hands move and the bell rings."),
        talk(223, "Brother Kojo", 2569, 3250, "Right on time for supper. Here's your fee."),
    ]),
    quest(55, "Monk's Friend", 1, &[(WOODCUTTING, 2000)], &[(563, 8)], &[
        talk(279, "Brother Omad", 2604, 3209, "A thief took the child's blanket. Nobody in the monastery can sleep."),
        inspect(61827, "Stone circle", 2562, 3222, "A line of wool leads to a bundle beside a thief's bedroll."),
        defeat(283, "Head Thief", 2564, 3224, "The thief abandons the bundle. The blanket is still warm."),
        talk(279, "Brother Omad", 2604, 3209, "At last, quiet! Find Cedric with the party wine. Take a log to fix his cart."),
        talk(280, "Brother Cedric", 2615, 3258, "The wheel hub split in two. A log will give us a new one.")
            .trade(&[(1511, 1)], &[]),
        inspect(61828, "Wine cart", 2617, 3257, "You carve a new hub and help Cedric set the cart upright."),
        talk(279, "Brother Omad", 2604, 3209, "A toast to our carpenter! Take these runes for the journey home."),
    ]),
    quest(56, "Murder Mystery", 3, &[(CRAFTING, 1406)], &[(995, 2000)], &[
        talk(61908, "Sinclair guard", 2740, 3561, "Lord Sinclair is dead. Look for evidence in his study."),
        inspect(61829, "Study window", 2746, 3576, "A scrap of green cloth clings to the broken latch."),
        inspect(61830, "Silver dagger", 2744, 3578, "A dusting of flour reveals a thumbprint with a crescent scar."),
        talk(61909, "Sinclair gardener", 2738, 3571, "Anna and David wear green. David said he used his poison on the fountain."),
        inspect(61831, "Garden fountain", 2736, 3564, "The weeds are thriving. No poison has touched this stone."),
        inspect(61832, "Family silver", 2742, 3568, "A crescent scar marks David's cup and Frank's spoon. Anna's fork is clean."),
        talk(61908, "Sinclair guard", 2740, 3561, "Who matches both the cloth and the print?")
            .puzzle(&["Anna", "David", "Frank"], 1),
        talk(61908, "Sinclair guard", 2740, 3561, "The unused poison settles it. The family has put up a reward for you."),
    ]),
    // A fixed Aquarius observation gives water runes and an uncut sapphire.
    quest(57, "Observatory Quest", 2, &[(CRAFTING, 2250)], &[(555, 25), (1623, 1)], &[
        talk(61910, "Observatory professor", 2440, 3188, "Goblins broke the telescope. Bring a bronze bar for a new tube."),
        inspect(61833, "Telescope bench", 2437, 3186, "You shape the bronze into a tube. The lens mould is missing.")
            .trade(&[(2349, 1)], &[]),
        inspect(61834, "Goblin cupboard", 2444, 3183, "The mould lies under a stack of bowls. A loose hinge rattles."),
        defeat(61911, "Goblin guard", 2446, 3184, "The guard retreats. You bring the mould to the kiln."),
        inspect(61835, "Lens kiln", 2435, 3179, "You melt the broken glass in the mould and polish the new lens."),
        inspect(61836, "Observatory telescope", 2441, 3161, "One pattern stands out. A figure pours water from an upturned jar."),
        talk(61910, "Observatory professor", 2440, 3188, "Which constellation did you find?")
            .puzzle(&["The Scales", "The Archer", "The Water Bearer"], 2),
        talk(61910, "Observatory professor", 2440, 3188, "Aquarius! Take these water runes and an uncut sapphire."),
    ]),
    quest(58, "Hazeel Cult", 1, &[(THIEVING, 1500)], &[(995, 2000)], &[
        talk(885, "Ceril Carnillean", 2565, 3271, "Our heirloom armour is gone. Someone left muddy footprints by the south wall."),
        talk(61912, "Clivet", 2587, 3236, "We move the raft by turning the three sluices. The first and last turn left."),
        inspect(61837, "River sluice", 2571, 3241, "A chalk arrow points right on the middle valve. You divert the current."),
        talk(61912, "Clivet", 2587, 3236, "Tell me the three turns before you take the raft.")
            .puzzle(&["Left, right, left", "Right, left, left", "Left, left, right"], 0),
        defeat(61913, "Alomone", 2591, 3235, "You recover the armour and find a note signed by the Carnillean butler."),
        inspect(61838, "Butler's wardrobe", 2572, 3268, "A cult emblem and a vial of poison are sewn into the coat lining."),
        talk(885, "Ceril Carnillean", 2565, 3271, "That coat was our butler's. You saved more than the family silver."),
    ]),
    quest(59, "Sheep Herder", 4, &[], &[(995, 3100)], &[
        talk(289, "Councillor Halgrive", 2616, 3302, "Four sheep have escaped quarantine. Ask Doctor Orbon for protective clothing."),
        talk(290, "Doctor Orbon", 2614, 3306, "Wear this suit. Guide each sheep into the pen and use the marked feed."),
        inspect(61839, "Red-marked sheep", 2607, 3347, "The red sheep follows the fence to the gate."),
        inspect(61840, "Green-marked sheep", 2621, 3368, "You steer the green sheep away from the road and into the pen."),
        inspect(61841, "Blue-marked sheep", 2603, 3373, "The blue sheep trots through the gap behind the others."),
        inspect(61842, "Yellow-marked sheep", 2611, 3394, "The last sheep enters the pen. You close the gate and distribute the feed."),
        inspect(61843, "Quarantine furnace", 2614, 3363, "You burn all four sets of remains and clean the pen."),
        talk(289, "Councillor Halgrive", 2616, 3302, "All four accounted for. The council will pay your fee."),
    ]),
    quest(60, "Scorpion Catcher", 1, &[(STRENGTH, 6625)], &[], &[
        talk(389, "Thormac", 2704, 3405, "Three scorpions crawled out of my cage. The seers can help you track them."),
        talk(388, "Seer", 2709, 3485, "I see a loose stone by a dungeon, a barbarian's barrel and a place of prayer."),
        inspect(61844, "Loose stone", 2885, 3397, "The first scorpion scuttles out of the crack and into the cage."),
        inspect(61845, "Outpost barrel", 2535, 3572, "The second scorpion has curled up beneath a barrel hoop."),
        talk(388, "Seer", 2709, 3485, "Which vision remains?")
            .puzzle(&["A market", "A monastery", "A mine"], 1),
        inspect(61846, "Monastery bench", 3051, 3487, "You coax the last scorpion down from the bench and lock the cage."),
        talk(389, "Thormac", 2704, 3405, "Three tails, six pincers. I'll fit a better latch this time."),
    ]).gates(0, &[], &[(PRAYER, 31)]),
    quest(IKOV, "Temple of Ikov", 1, &[(RANGED, 10500), (FLETCHING, 8000)], &[(87, 1)], &[
        talk(61914, "Lucien", 2574, 3320, "Bring me the staff from the temple north of here. This pendant opens the gate.")
            .trade(&[], &[(86, 1)]),
        inspect(61847, "Temple steps", 2677, 3405, "You find a pair of boots light enough to cross the crumbling bridge.")
            .trade(&[], &[(88, 1)]),
        inspect(61848, "Frost chest", 2674, 3409, "A quiver of ice arrows lies inside. Frost climbs the shafts."),
        talk(61915, "Guardian of Armadyl", 2680, 3410, "The fire warrior turns wood to ash and melts steel. What can quench him?")
            .puzzle(&["A wooden dart", "An ice arrow", "A steel spear"], 1),
        defeat(61916, "Fire Warrior of Lesarkus", 2684, 3412, "The flames go out and the inner sanctuary opens."),
        inspect(61849, "Staff pedestal", 2685, 3414, "A warning names Lucien as a thief. You leave the staff with the guardians."),
        defeat(61917, "Lucien's projection", 2578, 3322, "Lucien's shape dissolves into mist. His trail goes cold."),
        talk(61915, "Guardian of Armadyl", 2680, 3410, "The staff is safe. Wear our pendant so the other guardians know you."),
    ]).gates(0, &[], &[(RANGED, 40), (THIEVING, 42)]),
    quest(62, "The Hand in the Sand", 1, &[(THIEVING, 1000), (CRAFTING, 9000)], &[], &[
        talk(61918, "Bert", 2549, 3101, "I found a hand in my sandpit! If the guards hear about it I'll lose my job."),
        inspect(61850, "Yanille sandpit", 2546, 3102, "You find a ring engraved with the initials of a wizard."),
        talk(61919, "Zavistic Rarve", 2595, 3087, "That's Clarence's ring. He was last seen near Sandy's office in Brimhaven."),
        inspect(61851, "Sand company ledger", 2791, 3181, "Bert's shift ends at sunset in the old contract and midnight in the new one."),
        talk(61920, "Sandy", 2790, 3179, "If you saw the old contract, tell me when Bert was meant to finish.")
            .puzzle(&["Midnight", "Sunrise", "Sunset"], 2),
        inspect(61852, "Recording orb", 2793, 3181, "The orb catches Sandy admitting that Clarence discovered the forgery."),
        talk(61919, "Zavistic Rarve", 2595, 3087, "We can use that recording. I'll enchant the sandpit for Bert."),
        talk(61918, "Bert", 2549, 3101, "An honest shift and a pit that fills itself! I might actually see the sunset."),
    ]).gates(0, &[], &[(THIEVING, 17), (CRAFTING, 49)]),
    quest(63, "Sea Slug", 1, &[(FISHING, 7175)], &[(413, 1)], &[
        talk(696, "Caroline", 2716, 3303, "Kennith and his father went out to the fishing platform. Neither has come back."),
        talk(698, "Holgart", 2718, 3301, "I'll take you out. Those fishermen have been acting strangely."),
        inspect(61853, "Fishing platform", 2725, 3299, "A pale slug retreats from the lantern flame. Something scratches at the hatch."),
        talk(61921, "Kennith", 2729, 3300, "The slugs are everywhere. How will we keep them away?")
            .puzzle(&["Light a torch", "Use a net", "Douse the lantern"], 0),
        inspect(61854, "Crane controls", 2727, 3302, "Torch in hand, you swing the crane over the hatch and lower Kennith to safety."),
        talk(698, "Holgart", 2718, 3301, "Kennith is safe ashore. Caroline is waiting for you."),
        talk(696, "Caroline", 2716, 3303, "My son is home! Take these pearls from our catch."),
    ]).gates(0, &[], &[(FIREMAKING, 30)]),
    quest(64, "Dwarf Cannon", 1, &[(CRAFTING, 750)], &[], &[
        talk(208, "Captain Lawgof", 2568, 3459, "Patch the gaps in our fence, then find out why the lookout hasn't reported."),
        inspect(61855, "Broken railings", 2562, 3456, "You replace six broken railings with the captain's spares."),
        inspect(61856, "Lookout tower", 2567, 3440, "Small footprints lead away from the fallen sentry towards the goblin camp."),
        inspect(61857, "Goblin crates", 2622, 3392, "You lift a loose lid. Lollk jumps out and runs back to camp."),
        inspect(61858, "Cannon mechanism", 2571, 3460, "The spring needs winding, the safety switch needs oil and the barrel is loose."),
        talk(208, "Captain Lawgof", 2568, 3459, "Which part should I oil before you tighten the barrel?")
            .puzzle(&["Spring", "Barrel", "Safety switch"], 2),
        talk(61922, "Nulodion", 3012, 3451, "Here are my ammunition notes. Tell Lawgof the cannon takes a cast iron ball."),
        talk(208, "Captain Lawgof", 2568, 3459, "The first shot went straight through the target. That's a fine repair!"),
    ]),
    quest(WORKSHOP, "Elemental Workshop I", 1, &[(SMITHING, 5000), (CRAFTING, 5000)], &[(2890, 1)], &[
        talk(61923, "Seers' blacksmith", 2711, 3490, "A book across the road mentions metal that can turn aside magic. Look inside its cover."),
        inspect(61859, "Battered book", 2715, 3481, "A key hidden in the binding fits the workshop wall."),
        inspect(61860, "Odd wall", 2710, 3493, "The wall slides open. A seam of rock flexes as you approach."),
        defeat(1020, "Earth elemental", 2707, 3496, "The rock crumbles into a handful of elemental ore."),
        inspect(61861, "Workshop waterwheel", 2706, 3491, "You open the inlet and release the brake. The drive belt begins to turn."),
        inspect(61862, "Torn bellows", 2713, 3495, "You patch the leather. Each stroke feeds air to the furnace."),
        inspect(61863, "Elemental furnace", 2714, 3492, "Four lumps of coal from the hopper melt the ore into a bar."),
        inspect(61864, "Elemental anvil", 2711, 3492, "You hammer the metal into a small shield. Its surface ripples as it cools."),
        talk(61923, "Seers' blacksmith", 2711, 3490, "See how the metal catches the light? Keep the shield."),
    ]).gates(0, &[], &[(MINING, 20), (SMITHING, 20), (CRAFTING, 20)]),
    quest(WORKSHOP_II, "Elemental Workshop II", 1, &[(SMITHING, 7500), (CRAFTING, 7500)], &[(9733, 1)], &[
        talk(61924, "Digsite scholar", 3363, 3344, "An old schematic shows a second workshop beneath the first. Read the margin notes."),
        inspect(61865, "Beaten book", 3365, 3342, "A sketch places the crane claw above the lava. The press comes before the tank."),
        inspect(61866, "Workshop hatch", 2712, 3497, "You uncover a crane, a press and a water tank beneath the hatch."),
        inspect(61867, "Broken crane", 2708, 3498, "You fit a spare claw and lower the bar into the lava."),
        talk(61923, "Seers' blacksmith", 2711, 3490, "What comes after the lava?")
            .puzzle(&["The water tank", "The press", "The wind tunnel"], 1),
        inspect(61868, "Hydraulic press", 2707, 3500, "The ram flattens the hot bar. You turn the cart towards the tank."),
        inspect(61869, "Cooling tank", 2710, 3501, "You drain the tank and dry the bar in the wind tunnel."),
        inspect(61870, "Mind extractor", 2715, 3498, "A pulse runs through the primed bar. A mind rune appears on its surface."),
        inspect(61864, "Elemental anvil", 2711, 3492, "You shape a helmet with the rune above the brow."),
        talk(61923, "Seers' blacksmith", 2711, 3490, "The rune is still shining. Wear it well."),
    ]).gates(0, &[WORKSHOP], &[(MAGIC, 20), (SMITHING, 30)]),
    quest(CHOMPY, "Big Chompy Bird Hunting", 2, &[(COOKING, 1470), (RANGED, 735), (FLETCHING, 262)],
        &[(2883, 1), (2871, 1)], &[
        talk(61925, "Rantz", 2631, 2982, "Big bird for dinner! Bring four feathers for the flights. I'll find the bone tips."),
        inspect(61871, "Achey tree", 2626, 2976, "You cut a sturdy shaft and bind the feathers below a wolf bone tip.")
            .trade(&[(314, 4)], &[]),
        talk(61926, "Fycie", 2634, 2986, "The toads look much tastier to a bird after a puff of swamp gas."),
        inspect(61872, "Swamp bubbles", 2618, 2971, "You fill the bellows with gas and inflate a toad."),
        inspect(61873, "Ogre hunting ground", 2622, 2975, "You place the toad on a log. A large bird waddles into view."),
        defeat(61927, "Chompy bird", 2621, 2974, "You pluck the bird and carry it back to the fire."),
        inspect(61874, "Ogre spit", 2630, 2981, "You roast the bird with wild onions until the skin turns crisp."),
        talk(61925, "Rantz", 2631, 2982, "Good dinner! You take the bow and bellows. Next time bring two birds."),
    ]).gates(0, &[], &[(FLETCHING, 5), (COOKING, 30), (RANGED, 30)]),
    quest(ZOGRE, "Zogre Flesh Eaters", 1, &[(FLETCHING, 2000), (RANGED, 2000), (HERBLORE, 2000)],
        &[], &[
        talk(61928, "Grish", 2445, 3051, "Our dead walk again. Take this food and two potions, then find out who disturbed their resting place.")
            .trade(&[], &[(2878, 3), (3026, 2)]),
        defeat(2051, "Zogre", 2441, 3047, "The zogre falls beside a newly opened coffin."),
        inspect(61875, "Broken coffin", 2440, 3046, "A torn page shows black ink and a sketch of a skull. A signature reads Sithik."),
        talk(61929, "Sithik Ints", 2552, 3105, "I've never drawn a skull! Look at my books if you doubt me."),
        inspect(61876, "Sithik's desk", 2554, 3105, "The torn edge matches a missing page from a book of necromancy."),
        talk(61919, "Zavistic Rarve", 2595, 3087, "What was the subject of the damaged book?")
            .puzzle(&["Astrology", "Necromancy", "Divination"], 1),
        inspect(61877, "Ogre medicine chest", 2448, 3050, "You prepare a balm against disease and coat the arrow tips with a sour paste."),
        defeat(61930, "Slash Bash", 2438, 3045, "The tomb guardian collapses. You retrieve the ogres' ceremonial artefact."),
        talk(61928, "Grish", 2445, 3051, "We can mark a new burial ground with this. You have helped our people."),
    ]).gates(0, &[CHOMPY, 38], &[(SMITHING, 4), (HERBLORE, 8), (RANGED, 30)]),
    quest(BARBARIAN, "Barbarian Training", 0, &[], &[(11323, 1), (11340, 1)], &[
        talk(2725, "Otto Godblessed", 2500, 3488, "Bring two logs and a bronze bar. We begin with fire and finish with the river."),
        inspect(61878, "Bow drill", 2498, 3486, "You draw a bowstring back and forth until the log smoulders.")
            .trade(&[(1511, 1)], &[]),
        inspect(61879, "Pyre site", 2501, 3492, "You light a pyre ship in honour of a fallen warrior."),
        inspect(61880, "Barbarian anvil", 2503, 3486, "You forge a spearhead, fit a shaft and shorten the grip for a one-handed hasta.")
            .trade(&[(2349, 1), (1511, 1)], &[]),
        inspect(61881, "Leaping fish", 2504, 3494, "You land a leaping trout with the heavy rod and save its roe."),
        talk(2725, "Otto Godblessed", 2500, 3488, "Which part of the trout will thicken a potion?")
            .puzzle(&["Scales", "Tail", "Roe"], 2),
        inspect(61882, "Mixing bowl", 2502, 3487, "You stir the roe into two doses of potion, then practise a bare-handed catch."),
        talk(2725, "Otto Godblessed", 2500, 3488, "Take the rod and my notes. The river will teach you the rest."),
    ]).gates(0, &[], &[(FIREMAKING, 35), (FISHING, 55), (STRENGTH, 35), (AGILITY, 15),
                       (SMITHING, 5), (CRAFTING, 11), (HERBLORE, 4)]),
    quest(FIGHT_ARENA, "Fight Arena", 2, &[(ATTACK, 12175), (THIEVING, 2175)], &[(995, 1000)], &[
        talk(61931, "Lady Servil", 2565, 3197, "General Khazard has my husband and son. Get past the guards and find their cell."),
        inspect(61883, "Guard equipment", 2615, 3190, "You take a spare Khazard uniform from the rack.")
            .trade(&[], &[(74, 1), (75, 1)]),
        talk(253, "Khazard Guard", 2616, 3172, "A mug of Khali brew makes the night watch go faster. The barkeep knows me."),
        inspect(61884, "Arena bar", 2566, 3140, "You fetch the guard his drink and lift the keys as he nods off."),
        inspect(61885, "Servil cell", 2617, 3168, "Jeremy escapes through the back. His father is already in the ring."),
        defeat(61932, "Khazard ogre", 2600, 3165, "The ogre falls and Justin slips past the gate."),
        defeat(61933, "Khazard scorpion", 2598, 3163, "You dodge the sting. The general unleashes his hound."),
        defeat(61934, "Bouncer", 2596, 3162, "The hound falls. You leave the arena before the general can close the gate."),
        talk(61931, "Lady Servil", 2565, 3197, "Both my boys are safe. Please accept the purse we raised for their ransom."),
    ]),
    quest(GUTHIX, "While Guthix Sleeps", 5, &[], GUTHIX_REWARDS, &[
        talk(61935, "Radimus Erkle", 2725, 3348, "Our agents lost Movario near the battlefield. Speak with Ivy about his trail."),
        talk(61936, "Ivy Sophista", 2891, 3433, "His laundry carries a distinct scent. A trained broav could follow it."),
        inspect(61886, "Broav trap", 2548, 2906, "You catch a broav and train it to follow the scent on the cloth."),
        inspect(61887, "Battlefield trail", 2524, 3224, "The broav sniffs out a trapdoor beneath the dead leaves."),
        inspect(61888, "Pressure lock", 2521, 3226, "Two five-kilo weights balance a tray. A ruby key on the tray weighs two kilos."),
        talk(61937, "Temple Knight agent", 2522, 3228, "How much weight must replace the key as you lift it?")
            .puzzle(&["Two kilos", "Five kilos", "Ten kilos"], 0),
        inspect(61889, "Movario's notes", 2520, 3229, "Lucien seeks the Stone of Jas. A sketch shows a hand reaching beneath a waterfall."),
        talk(61936, "Ivy Sophista", 2891, 3433, "Our scouts found a second entrance beneath the fortress. Take a disguise."),
        inspect(61890, "Fortress prison", 3015, 3517, "You release the prisoner and copy the orders for Lucien's gathering."),
        inspect(61891, "Snowy clearing", 3032, 3556, "Lucien strikes down the defenders. A survivor points you towards the chasm."),
        inspect(61892, "Chasm shrine", 3242, 3198, "You set the key in a stone hand. Four streams converge and a guardian rises."),
        defeat(61938, "Balance Elemental", 3245, 3196, "The guardian dissolves. The Stone of Jas pulses as Lucien appears."),
        defeat(8349, "Tormented demon", 3248, 3197, "The first demon drops. A second one blocks the way out."),
        defeat(8358, "Tormented demon", 3250, 3199, "The second demon falls. Lucien has escaped with the Stone."),
        talk(61935, "Radimus Erkle", 2725, 3348, "We must prepare for his return. Take the piece of dragon metal recovered from the wreckage."),
    ]).gates(270, &[IKOV, 34, 31, ZOGRE, 62], &[(SUMMONING, 23), (HUNTER, 55), (THIEVING, 60),
                                    (DEFENCE, 65), (HERBLORE, 65), (FARMING, 65), (MAGIC, 75)])
        .random_item(&[(14472, 1), (14474, 1), (14476, 1)]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_routes_have_valid_dialogue_and_stable_save_keys() {
        assert_eq!(QUESTS.len(), 26);
        assert_eq!(QUESTS.iter().map(|q| q.qp).sum::<u16>(), 53);
        for id in (50..=71).chain([200, 201, 210, 211]) {
            let q = QUESTS.iter().find(|q| q.id == id).unwrap();
            assert_eq!(q.steps[0].kind, Kind::Talk);
            assert_eq!(q.steps.last().unwrap().kind, Kind::Talk);
            assert!(q.steps.len() < 100);
            for (i, s) in q.steps.iter().enumerate() {
                if !s.answers.is_empty() {
                    assert_eq!(s.kind, Kind::Talk);
                    assert!((2..=4).contains(&s.answers.len()));
                    assert!(s.correct < s.answers.len());
                    assert!(i > 0 && i + 1 < q.steps.len());
                }
                for &(item, n) in s.take {
                    assert!(matches!(item, 1511 | 314 | 2349) && n > 0);
                }
            }
        }
    }

    #[test]
    fn quest_chains_and_gates() {
        assert_eq!(find(BIOHAZARD).unwrap().requires, &[PLAGUE]);
        assert_eq!(find(WORKSHOP_II).unwrap().requires, &[WORKSHOP]);
        assert_eq!(find(ZOGRE).unwrap().requires, &[CHOMPY, 38]);
        assert_eq!(find(GRAND_TREE).unwrap().skills, &[(AGILITY, 25)]);
        assert_eq!(find(BARBARIAN).unwrap().qp, 0);
        let q = find(GUTHIX).unwrap();
        assert_eq!(q.min_qp, 270);
        assert_eq!(q.requires, &[IKOV, 34, 31, ZOGRE, 62]);
        assert_eq!(q.items.iter().filter(|&&i| i == (62250, 1)).count(), 4);
        assert!(q.item_choice.is_empty());
        assert_eq!(q.random_items, &[(14472, 1), (14474, 1), (14476, 1)]);
        assert!(q.items.contains(&(995, 5000)));
    }

    #[test]
    fn first_batch_rewards() {
        assert_eq!(find(PLAGUE).unwrap().items, &[(1506, 1), (1505, 1)]);
        let waterfall = find(WATERFALL).unwrap();
        assert_eq!(waterfall.qp, 1);
        assert_eq!(waterfall.xp, &[(ATTACK, 13750), (STRENGTH, 13750)]);
        assert_eq!(
            waterfall.items,
            &[(1601, 1), (1601, 1), (2357, 1), (2357, 1), (299, 40)]
        );
        let merlin = find(MERLIN).unwrap();
        assert_eq!((merlin.qp, merlin.items[0]), (6, (35, 1)));
        let fishing = find(FISHING_CONTEST).unwrap();
        assert_eq!((fishing.qp, fishing.xp[0]), (1, (FISHING, 2437)));
        assert_eq!(find(VILLAGE).unwrap().items, &[(589, 1)]);
        assert_eq!(find(57).unwrap().items, &[(555, 25), (1623, 1)]);
        assert_eq!(find(63).unwrap().items, &[(413, 1)]);
    }

    #[test]
    fn zogre_supplies_are_granted_only_at_admission() {
        let q = find(ZOGRE).unwrap();
        assert_eq!(q.qp, 1);
        assert_eq!(q.requires, &[CHOMPY, 38]);
        assert_eq!(q.skills, &[(SMITHING, 4), (HERBLORE, 8), (RANGED, 30)]);
        assert_eq!(q.xp, &[(FLETCHING, 2000), (RANGED, 2000), (HERBLORE, 2000)]);
        assert!(q.items.is_empty());
        assert_eq!(q.steps[0].give, &[(2878, 3), (3026, 2)]);
        assert!(q.steps[1..].iter().all(|s| s.give.is_empty()));
        assert!(q.steps.iter().all(|s| s.take.is_empty()));
    }
}
