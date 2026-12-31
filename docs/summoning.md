# Summoning in the native world

## Your first familiar

1. Hunt wolves near (2872, 3437) for wolf bones and charms. Collect two sets of wolf bones and two gold charms. Goblins, giants, demons and some other monsters also drop charms.
2. Buy two empty pouches and 14 spirit shards from the shop near (2926, 3443) in Taverley. The shop near (2524, 3056) also sells supplies.
3. At the obelisk at (2925, 3442) or (2525, 3056), choose **Infuse pouch** and **Spirit wolf** twice. Choose **Make ten scrolls** and **Spirit wolf** to convert one pouch into ten Howl scrolls.
4. Select **Summon** on the remaining pouch. Attack a nearby monster and select **Cast** on a Howl scroll to break combat. A wolf follows for six minutes. Click your follower to check its time and special points, use a special or dismiss it.

## Supported recipes

Every recipe uses one empty pouch, one charm, the listed shards and one secondary ingredient. The world applies its XP multiplier and keeps fractional Summoning XP across sessions. For example, five spirit wolf pouches give 24 XP at the base rate.

| Familiar | Level | Charm | Shards | Ingredient | Base pouch XP | Minutes | Special |
| --- | ---: | --- | ---: | --- | ---: | ---: | --- |
| Spirit wolf | 1 | Gold | 7 | Wolf bones | 4.8 | 6 | Howl breaks combat and scares the target away |
| Dreadfowl | 4 | Gold | 8 | Raw chicken | 9.3 | 4 | Dreadfowl strike adds damage |
| Spirit scorpion | 19 | Crimson | 57 | Bronze claws | 83.2 | 17 | Venom shot poisons the target |
| Compost mound | 28 | Green | 47 | Compost | 49.8 | 24 | Generate compost produces a bucket of compost |
| Bronze minotaur | 36 | Blue | 102 | Bronze bar | 316.8 | 30 | Bronze bull rush adds damage |
| Spirit terrorbird | 52 | Gold | 12 | Raw beef | 68.4 | 36 | Tireless run restores run energy based on Agility |

In multi-way combat, familiars assist when you attack nearby monsters. Damage and poison specials apply on your next eligible swing against the selected target. A special uses one matching scroll and some of the familiar's 60 rechargeable points. Type `::summon` for status, `::summon special` to activate the special or `::summon dismiss` to send a follower away.

The terrorbird carries up to 12 individual, unstackable items. Use `::summon store 1` for your first inventory slot and `::summon take` to retrieve as much as fits. Expiry, dismissal and logout return cargo to your inventory. If your pack fills, free space and use `::summon take` again. Unclaimed cargo survives a restart. Active followers leave on logout.

## Pets

At an obelisk, **Call cat** or **Call dog** adopts a kitten or Labrador puppy for 100 coins. Recall an adopted pet anywhere with `::summon cat` or `::summon dog`. Pets share the follower slot with familiars. Feed fish to cats and meat to dogs through their menu or with `::summon feed`. Pets grow up after three hours of active, well-fed time. Hunger pauses growth at 75% and sends a pet home after 30 minutes without food. Calling a hungry pet back consumes one suitable food. Hunger and growth persist between sessions.

## Scope

The native implementation includes the six recipes above and two pet species. The placements beside the shops, charm probabilities, pet adoption, hunger schedule and combat tuning are native adaptations. Interactions use the existing inventory, NPC and dialogue packets. The original Summoning tab, other familiar species, quest-specific unlocks and legacy RT4 follower controls are outside this implementation.
