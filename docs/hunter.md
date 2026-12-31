# Hunter in the native world

Buy a bird snare, box trap, butterfly net or butterfly jars from Aleck near (2566, 3084) or the Nardah Hunter Shop near (3443, 2902). Use `::pos` to see your coordinates. Click a trap animal to learn its level and method.

## Your first catch

At level 1, stand on a clear tile near the crimson swifts at (2603, 2892) and select **Lay** on a bird snare. After eight ticks, **Check** a full snare to receive 34 base Hunter XP, feathers, bones, raw bird meat and the snare. **Take** a collapsed snare to try again. You can **Dismantle** an armed trap early.

Only the owner can collect a trap. Make room for both the gear and the catch. If you run out of space, you can check again before the trap expires. You start with one trap and gain another at levels 20, 40, 60 and 80.

| Method | Where to try it | Level | Base XP |
| --- | --- | ---: | ---: |
| Lay a box trap near a ferret | (2318, 3501) | 27 | 100 |
| Lay a box trap near a chinchompa | (2323, 3538) | 53 | 198 |
| Lay a box trap near a carnivorous chinchompa | (2562, 2927) | 63 | 265 |
| Set a deadfall at the wild kebbit boulder | (2316, 3524) | 23 | 128 |
| Set a net on the swamp lizard tree | (3536, 3448) | 29 | 152 |
| Set a marasamaw plant for a common jadinko | (2965, 2932) | 70 | 350 |

A deadfall requires a knife and consumes one set of ordinary logs. A young tree requires a small fishing net and a rope in your pack. Select **Set-trap** on the boulder, tree or plant. See the [species and site tables](../rust/crates/rs2009-server/src/world/hunter/data.rs) for all levels, products and locations.

After 100 ticks without collection, a closed or collapsed trap leaves its reusable equipment on the ground. Logging out removes active traps and forfeits uncollected catches. Reusable equipment returns on login. If your pack was full, free some space and type `::hunter` to recover the rest and check your trap count.

## Direct catches

- **Butterflies.** Carry or equip a butterfly net and bring an empty butterfly jar. Start with a ruby harvest near (2328, 3526) at level 15. Select **Catch** to fill a jar and **Release** to reuse it.
- **Implings.** Enter the crop circle at (3160, 3296) and buy an impling jar from Elnock near (2589, 4313) for one coin. Use a butterfly net to catch a baby impling at level 17. The same jar and net work in the wild. A baby impling awards 18 base XP in Puro-Puro or 20 outside. Leave through the portal at (2592, 4320).
- **Falconry.** At level 43, pay Matthias 500 coins near (2375, 3607). Select **Catch** on a spotted kebbit in the enclosure and keep two slots free for bones and fur. Dark and dashing kebbits require levels 57 and 69. Talk to Matthias again or leave the enclosure to return the falcon.

## Native adaptations

The supplied revision 530 data lacks marasamaw plants and jadinkos. The native world adds a permanent plant, a common jadinko and a withered vine reward using reserved IDs 61000–61005. The plant needs no inventory item. The chosen location, level and XP are native settings. Puro-Puro uses a fixed portal pair and ten added impling spawns. Filled jars support release only. The server applies its configured XP rate to the base values above.
