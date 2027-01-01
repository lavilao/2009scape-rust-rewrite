# Jukebox source audit

Audited on January 1, 2027 against 2009Scape commit
`88f3482b0f86f9d8e22bab6172950c664d512d33`. This audit reads source text and
catalog metadata. It does not read or retrieve music archives, MIDI or audio.

The current built-in catalog has 576 distinct named archive IDs. Its native
rule inventory covers 501. Of the remaining 75, seven have explicit gameplay
unlock callbacks in the pinned Java or Kotlin source, two are marked unavailable
by the metadata, and 66 have no matching gameplay callback or configured location
rule in this source revision. An absent callback establishes a source gap. It
does not establish that a track was deliberately inaccessible in the original game.

The literal request for 668 named tracks with correct unlock conditions remains
unfulfilled. The figure 668 describes the locally observed index-6 file inventory
in the existing cache audit. The pinned text dump has 633 interface rows, 580
named rows, seven duplicate named IDs and 573 distinct named IDs. Three further
named entries come from the previously extracted index-17 enum metadata. A file
count cannot supply a name or an unlock condition for every file. This source
audit independently reran the text-catalog comparison and did not recount cache files.

The successful verification command was

```sh
python3 rust/tests/music-catalog-audit.py /tmp/rs530-source-golem
```

It returned the pinned dump SHA-256
`9c4548d8c46e82d869993c719dfb42dccdd963bdc9d8a1fdc4729c5382efd23a`
and all of the row counts above. The three enum additions are Winter Funfare
(592), The Dance of the Snow Queen (593) and Cavernous Mythology (595).

The search covered all 3,575 Java and Kotlin files under `Server/src`.
Case-insensitive `git grep -n -I -i music` produced 303 matching lines.
Those lines were inspected for explicit player unlocks, region music assignments,
dynamic-region assignments and packet-only playback. The 75-entry set below was
computed by subtracting region, tile-zone, automatic, quest-completion and
activity-entry IDs from the current catalog. Administrative unlock-all and
administrative clicks on locked entries were excluded from gameplay coverage.
Packet-only playback commands also do not establish an unlock condition.

The seven explicit callbacks have the following conditions. Their presence is
evidence for implementing these particular rules. This document adds no runtime
hook, and does not claim the native condensed holiday route reproduces these events.

| Callback | IDs | Pinned source evidence and exact condition |
| --- | --- | --- |
| Guild entry | 634 | `WarriorsGuild.java` lines 45–56 unlock on an accepted door action. Door 15653 qualifies. Door 1530 qualifies only at (2837, 3549, 0). Lines 90–91 accept Attack + Strength at least 130, or either skill at level 99. Rejected entry grants nothing. |
| Snowstorm | 189, 208, 209 | `SnowStormHolidayRandomNPC.kt` lines 19 and 34–36 choose one random ID from [189, 208, 209, 532, 547, 592] for each player returned by the local-player query with radius 8 when the snowstorm initializes. Each affected player receives one random grant. `HolidayRandomEvents.kt` registers the event as Christmas. `HolidayRandoms.kt` gates the timer on holiday random events and the December 1–31 date window or force flag. |
| Easter eggs | 502, 273 | `EasterEvent.kt` lines 106–137 increment the saved annual eggs-broken count. Multiples of five unlock the first still-locked entry in [502, 273, 603], with counts 10 and 15 reserved for the emote and ears branches. With none owned, counts 5, 20 and 25 grant 502, 273 and 603. Lines 218–226 define the IDs and ordered list. The event is active during April or under its force flag. |
| Grim greeting | 571 | `GrimDialogue.kt` lines 21–27 unlock when the greeting opens with `hween2:grim_spoken` false. The source associates the dialogue with NPC 6390 in `getIds()`. The header identifies a later 2021 Halloween event, so this callback does not demonstrate implementation of the metadata hint’s original 2008 event. |

Only 556 Sarah’s Lullaby and 557 Historic Memories have the explicit reference
hint `not unlockable!`. The other 66 unsupported entries retain their source
hints below. No coordinates, quest stages or automatic grants have been inferred
from their titles or hints. Goblin Village (313), Venomous (450) and Jungle
Community (483), for example, need a supported boundary or interaction before a
native location rule can be added.

| ID | Title | Reference hint | Audit status |
| --- | --- | --- | --- |
| 44 | Right On Track | during Forgettable Tale... | No source trigger found |
| 189 | Land of Snow | during or after the Christmas 2007 holiday event. | Snowstorm |
| 200 | The Mollusc Menace | during Slug Menace. | No source trigger found |
| 204 | Roc and Roll | during My Arm's Big Adventure. | No source trigger found |
| 206 | Floating Free | during An Enlightened Journey. | No source trigger found |
| 208 | Jungle Island XMAS | during or after the Christmas 2006 holiday event. | Snowstorm |
| 209 | Jungle Bells | during or after the Christmas 2006 holiday event. | Snowstorm |
| 210 | Sea Shanty XMAS | during or after the Christmas 2006 holiday event. | No source trigger found |
| 221 | Jester Minute | during Fremennik Isles. | No source trigger found |
| 234 | Creature Cruelty | during Tower of Life. | No source trigger found |
| 235 | Magic Magic Magic | during Tower of Life. | No source trigger found |
| 237 | Work Work Work | during Tower of Life. | No source trigger found |
| 239 | Brain Battle | on completion of The Great Brain Robbery. | No source trigger found |
| 273 | Easter Jig | during or after the Easter 2007 holiday event. | Easter eggs |
| 281 | Slice of Silent Movie | during Another Slice of H.A.M.. | No source trigger found |
| 283 | Everlasting | during Dream Mentor. | No source trigger found |
| 298 | Illusive | during Dream Mentor. | No source trigger found |
| 299 | Inadequacy | during Dream Mentor. | No source trigger found |
| 300 | Untouchable | during Dream Mentor. | No source trigger found |
| 301 | Down and Out | during Dream Mentor. | No source trigger found |
| 302 | On the Up | during Dream Mentor. | No source trigger found |
| 313 | Goblin Village | at Goblin Village. | No source trigger found |
| 382 | Lore and Order | during King's Ransom. | No source trigger found |
| 414 | The Longramble Scramble | during Path of Glouphrie. | No source trigger found |
| 416 | Healin' Feelin' | during Path of Glouphrie. | No source trigger found |
| 417 | Terrorbird Tussle | during Path of Glouphrie. | No source trigger found |
| 427 | Bolrie's Diary | during Path of Glouphrie. | No source trigger found |
| 429 | Roots and Flutes | during Back to my Roots. | No source trigger found |
| 436 | Forgettable Melody | during Forgettable Tale... | No source trigger found |
| 437 | Zanik's Theme | during Land of the Goblins. | No source trigger found |
| 440 | Temple of Tribes | during Land of the Goblins. | No source trigger found |
| 450 | Venomous | at the Scorpion Pit in the Wilderness. | No source trigger found |
| 455 | Scarabaeoidea | during Dealing with Scabaras. | No source trigger found |
| 468 | Shaping Up | during As a First Resort... | No source trigger found |
| 472 | Spa Bizarre | during As a First Resort... | No source trigger found |
| 477 | Hot 'n' Bothered | during As a First Resort... | No source trigger found |
| 483 | Jungle Community | to the north of Tai Bwo Wannai Village. | No source trigger found |
| 485 | The Noble Rodent | during Rat Catchers. | No source trigger found |
| 499 | Creepy | during Kennith's Concerns. | No source trigger found |
| 500 | A New Menace | during Kennith's Concerns. | No source trigger found |
| 502 | Bittersweet Bunny | during or after the Easter 2008 holiday event. | Easter eggs |
| 508 | Meddling Kids | during Royal Trouble. | No source trigger found |
| 509 | Corridors of Power | during Royal Trouble. | No source trigger found |
| 510 | Slither and Thither | at the sea snake cave in Royal Trouble. | No source trigger found |
| 513 | Conspiracy: Part 1 | during Myreque Part IV. | No source trigger found |
| 516 | Conspiracy: Part 2 | during Myreque Part IV. | No source trigger found |
| 518 | The Terrible Tunnels | during Myreque Part IV. | No source trigger found |
| 522 | Icy a Worried Gnome | during the Perils of Ice Mountain. | No source trigger found |
| 523 | Icy Trouble Ahead | during the Perils of Ice Mountain. | No source trigger found |
| 526 | Arma Gonna Get You | during TokTz-Ket-Dill. | No source trigger found |
| 536 | Cool for Ali Cats | during Smoking Kills. | No source trigger found |
| 542 | Lament | during Enakhra's Lament. | No source trigger found |
| 543 | Slain to Waste | during Smoking Kills. | No source trigger found |
| 545 | Cabin Fever | during Cabin Fever. | No source trigger found |
| 546 | Last Stand | during Swan Song. | No source trigger found |
| 550 | Something Fishy | during Rocking Out. | No source trigger found |
| 551 | A Pirate's Life for Me | during Rocking Out. | No source trigger found |
| 554 | Troubled Spirit | during Spirit of Summer. | No source trigger found |
| 555 | Ardougne Ago | during Meeting History. | No source trigger found |
| 556 | Sarah's Lullaby | not unlockable! | Unavailable |
| 557 | Historic Memories | not unlockable! | Unavailable |
| 566 | Zombie Invasion | during Defender of Varrock. | No source trigger found |
| 567 | Dream Theatre | during Defender of Varrock. | No source trigger found |
| 571 | The Art of Hocus-Pocus | during or after the Halloween 2008 holiday event. | Grim greeting |
| 577 | Mastermindless | during Recipe for Disaster. | No source trigger found |
| 593 | The Dance of the Snow Queen | during or after the Christmas 2008 holiday event. | No source trigger found |
| 596 | The Phoenix | during the In Pyre Need quest. | No source trigger found |
| 614 | Pinball Wizard | during the Pinball random event. | No source trigger found |
| 615 | Beetle Juice | during Contact! | No source trigger found |
| 616 | Back to Life | during Contact! | No source trigger found |
| 622 | Waking Dream | during your dream in Lunar Diplomacy. | No source trigger found |
| 623 | Dreamstate | during your dream in Lunar Diplomacy. | No source trigger found |
| 634 | Warriors' Guild | at the Warriors' Guild. | Guild entry |
| 643 | The Last Shanty | during the Darkness of Hallowvale. | No source trigger found |
| 646 | Night of the Vampyre | during the Darkness of Hallowvale. | No source trigger found |

The runtime work remaining includes native routes for the seven documented
callback entries, with their eligibility and event conditions preserved, and
source-backed decisions for the other 66 hints. If all seven callback entries
were correctly implemented, current distinct named coverage would become 508
and 68 entries would remain without a native rule, including the two unavailable
entries. Completion-time grants for missing quest scenes would be a chosen native
approximation. They would need explicit documentation and tests, and would not
establish the original scene timing. Correcting the issue’s numeric premise also
requires an explicit acceptance decision. The existing evidence supports keeping
issue #89 open.

The ledger below records SHA-256 hashes of the source text read from the pinned
Git objects. Paths in the callback table are resolved by these full paths.

| Pinned source path | SHA-256 |
| --- | --- |
| `dumps/530/music_location_unlocks.txt` | `9c4548d8c46e82d869993c719dfb42dccdd963bdc9d8a1fdc4729c5382efd23a` |
| `Server/data/configs/music_regions.json` | `c39fc9ce4fb8773c9662847f6731fcfad0b78c078baeb7a858c6bdf93a818334` |
| `Server/data/configs/music_tiles.json` | `f7a538752a642057363a04c61e0dede7dc191177f81e63c5e1439f6383e6a898` |
| `Server/src/main/content/region/asgarnia/burthorpe/handlers/wguild/WarriorsGuild.java` | `52e5b319c1ebc1c453bc47b399e8e95883939c78c97142dcdc82798824e712d2` |
| `Server/src/main/core/game/worldevents/holiday/christmas/randoms/SnowStormHolidayRandomNPC.kt` | `be1b7e31605e220d3b8a5c50ec588f99149b8c01ccb869d23caf6366423407f0` |
| `Server/src/main/core/game/worldevents/holiday/easter/EasterEvent.kt` | `53988dec1bf75ce13c1ed977959d47ccd715c0c68171740d3968539aca1cc025` |
| `Server/src/main/core/game/worldevents/holiday/halloween/GrimDialogue.kt` | `d87485ed232b7a378ff2228f3611cfb7707cac6d7c29ae7aa0c2c4d8d4deeb95` |
| `Server/src/main/core/game/worldevents/holiday/HolidayRandomEvents.kt` | `730f00b019ceedcc7783bbfaab06ab32e968bf32167cb0a01ce4abb657237515` |
| `Server/src/main/core/game/worldevents/holiday/HolidayRandoms.kt` | `dc2ee2eef3014d223714321d682f2636f83ee8626d8c8644742eb0c54174394f` |
| `Server/src/main/content/global/handlers/iface/tabs/MusicTabInterface.kt` | `cb4993b32e2a1be64e8095a9e5543b684e04eaafe7fefac3dd4982d2518c4bd0` |
| `Server/src/main/core/game/system/command/sets/AudioCommandSet.kt` | `46724717c4bca9c2ec8ccb8901796f38f4a58fe23cdc25d5e24c12b01bd2bf1f` |

## Warriors’ Guild callback integration

The native door at the source location (2837, 3549, 0), object 1530, now checks
base Attack and Strength levels against the pinned source rule. An accepted
action opens or closes the existing native door and grants metadata entry 634
once. Either base level 99 qualifies independently of the combined-level gate.
Temporary boosts and drains do not change the base-level test. Rejected,
distant, wrong-plane and missing-object interactions grant nothing. The unlock
uses the ordinary persisted per-character metadata snapshot.

This implements one of the seven callbacks identified by the audit. The native
rule inventory now covers 502 distinct named entries. Six audited callbacks
remain unwired, and 74 named entries have no native unlock rule, including the
two entries explicitly marked unavailable. The original audit above records the
501-entry baseline. No music archives, MIDI or audio are fetched or generated.

The location comes directly from WarriorsGuild.java. Native door rendering and
collision still use the existing toggle_door implementation and its geometry
fallback when no local terrain reference is loaded. This callback does not
establish a graphical or cache-geometry acceptance run for the guild.
