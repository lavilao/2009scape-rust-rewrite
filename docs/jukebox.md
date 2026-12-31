# Music controls and discovery

Press **J** or select the music tab to see unlocked entries. Click a title to play it across area changes. Choose **Auto** to follow your location again, or **Stop** to silence playback through area changes and level gains. **M** controls volume without changing the selection. **Show all** includes locked entries. Use the wheel or the page buttons to browse.

The server checks the character’s location and completed quest records on login and on world ticks. Unlocks survive logout. The client reports the current track after the audio worker successfully opens it. Playback requires a local cache, a soundfont and a sound device. The catalogue does not need an audio device.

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
login and retained in the character save. Area and quest unlocks continue to
use the existing native rules. The audit reads only the pinned text object
and checks every catalog row and the reference file's SHA-256 hash.

    python3 rust/tests/music-catalog-audit.py /path/to/trusted/reference

Issue #89 remains open. The source does not supply 668 unique named entries,
and a catalog hint alone does not implement every missing unlock condition.
No music files are included or downloaded by this audit.

The metadata extractor reads only the index-17 reference table and enum group
5, verifies their pinned SHA-256 hashes, and supports an offline rerun.
It never requests music archives.

    python3 rust/tests/music-enum-metadata.py /path/to/trusted/reference /tmp/rs530-enum-metadata
    python3 rust/tests/music-enum-metadata.py /path/to/trusted/reference /tmp/rs530-enum-metadata --offline
    python3 rust/tests/music-catalog-audit.py /path/to/trusted/reference --enum-metadata /tmp/rs530-enum-metadata
