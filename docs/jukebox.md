# Music controls and discovery

Press **J** or select the music tab to see unlocked entries. Click a title to play it across area changes. Choose **Auto** to follow your location again, or **Stop** to silence playback through area changes and level gains. **M** controls volume without changing the selection. **Show all** includes locked entries. Use the wheel or the page buttons to browse.

The server checks the character’s location and completed quest records on login and on world ticks. Entering a Mage Training Arena room or a player-owned house also grants its associated entry after arrival. Unlocks survive logout. Discovery updates preserve manual selection and Stop mode. The client reports the current track after the audio worker successfully opens it. Playback requires a local cache, a soundfont and a sound device. The catalogue does not need an audio device.

## Data checked against revision 530

The reference revision is 2009Scape commit `88f3482b0f86f9d8e22bab6172950c664d512d33`. The two location tables under Server/data/configs give 643 distinct regions and 15 special zones. Overlapping special zones follow table order. An unmapped tile uses the default playback track without unlocking it. The native routes grant quest tracks on completion, including themes associated with intermediate scenes in the reference.

The client reads archive IDs from the index 6 reference table and joins index 17 enums 1345 and 1351 by button number. In this cache, 633 buttons resolve to 612 distinct files. Only 576 of the 668 files have a nonblank title in this mapping. The title screen has a separate named entry. Missing labels use the file number unless a built-in label is available. The lowercase enum also contains placeholders. Some files have no mapped unlock condition.

The following test reads only the reference tables and enum metadata. Set RS2009_CACHE to a local 530 cache directory and run it from the Rust workspace.

    cargo test --locked -p rs2009-client --lib revision_530_catalogue -- --ignored

## Built-in text catalog

The built-in catalog preserves 576 unique named archive IDs. The pinned
revision's music_location_unlocks.txt supplies 573 of them. Its 633 rows contain
580 named rows, seven duplicate named IDs and 53 blank rows. Index-17 enums
1345, 1349 and 1351 add Winter Funfare, The Dance of the Snow Queen and
Cavernous Mythology. The enum mapping contains 583 named rows, seven duplicate
named IDs and 50 blank rows. The first named row for each
archive provides its title and unlock hint. This table is available without a
cache. Clicking a locked entry shows its reference hint.

The ten automatically available archive IDs in that metadata are granted on
login and retained in the character save. Area, quest and activity entry
unlocks use the native rules described below. The audit reads only the pinned text object
and checks every catalog row and the reference file's SHA-256 hash.

    python3 rust/tests/music-catalog-audit.py /path/to/trusted/reference

Issue #89 remains open. The source does not supply 668 unique named entries,
and a catalog hint alone does not implement every missing unlock condition.
No music files are included or downloaded by this audit.

## Native unlock coverage

The rule inventory covers 501 of the 576 named archive IDs through area
discovery, automatic grants, completed quests and activity entry. This is a
count of distinct named IDs with a rule, so overlapping rules count once.
It does not establish that every reference scene is implemented.

The following associations add nine previously uncovered IDs to the prior
490. Their titles and unlock descriptions come from the pinned
`dumps/530/music_location_unlocks.txt`. Quest save keys are native identifiers.

| Native trigger | Archive IDs and titles | Reference condition |
| --- | --- | --- |
| Complete A Soul's Bane, quest 33 | 565 Wrath and Ruin, 600 Method of Madness, 602 Fear and Loathing | Tolna's rift anger, confusion and fear rooms |
| Complete What Lies Below, quest 34 | 250 Surok's Theme | Complete What Lies Below |
| Complete Cold War, quest 46 | 216 Espionage | During Cold War |
| Enter the Alchemist room | 535 Golden Touch | Alchemists' Playground |
| Enter the Graveyard room | 533 Roll the Bones | Creature Graveyard |
| Enter the Enchantment room | 541 The Enchanter | Enchanting Chamber |
| Enter a player-owned house | 454 Home Sweet Home | Player-owned house |

The Telekinetic room also explicitly grants 534 Mind Over Matter. That ID
already has an area rule, so its entry hook does not increase the coverage
count. The four room associations follow the reference room identities in
`Server/src/main/content/minigame/mta/MTAType.java` and the text unlock
descriptions. The house hook follows `HouseManager.enter` in
`Server/src/main/content/global/skill/construction/HouseManager.kt`, which
unlocks 454 in its entry callback for ordinary and building modes.

The native quest routes grant the associated room and scene entries at
completion. This follows the existing native completion convention for
quests whose reference unlocks occur in intermediate scenes. Arena and
house entry hooks grant after successful arrival. A rejected level check,
teleblock or portal proximity check grants nothing. Repeated discoveries
send no duplicate `UNLOCKS` snapshot.

The remaining 75 named IDs have no native unlock rule. Two are explicitly
unavailable in the reference metadata, 556 Sarah's Lullaby and 557 Historic
Memories. The other 73 remain gaps, including quest scenes, activities and
holiday content. Their catalog hints remain visible when browsing locked
entries. No additional unlock is inferred from a title or an audio file.

The metadata extractor reads only the index-17 reference table and enum group
5, verifies their pinned SHA-256 hashes, and supports an offline rerun.
It never requests music archives.

    python3 rust/tests/music-enum-metadata.py /path/to/trusted/reference /tmp/rs530-enum-metadata
    python3 rust/tests/music-enum-metadata.py /path/to/trusted/reference /tmp/rs530-enum-metadata --offline
    python3 rust/tests/music-catalog-audit.py /path/to/trusted/reference --enum-metadata /tmp/rs530-enum-metadata

## Additional quest and challenge discoveries

The Lost Tribe now grants archive 420 on quest 30 completion. The pinned text
metadata associates that entry with the goblin mines below Lumbridge. This uses
the existing native completion convention while its quest route remains condensed.

Starting an invited Champion's Challenge grants archive 525, Title Fight. The
reference hint places it in the underground challenge area. The native private
encounter shares the surface arena, so its successful start supplies the discovery
trigger. Qualifiers, rejected options and attempts while another encounter is
active grant nothing. Repeating the request sends no duplicate snapshot, and the
unlock survives relogin. These two associations increase distinct coverage from
499 to 501 named IDs. They use metadata only.
