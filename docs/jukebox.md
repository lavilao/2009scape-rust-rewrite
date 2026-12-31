# Music controls and discovery

Press **J** or select the music tab to see unlocked entries. Click a title to play it across area changes. Choose **Auto** to follow your location again, or **Stop** to silence playback through area changes and level gains. **M** controls volume without changing the selection. **Show all** includes locked entries. Use the wheel or the page buttons to browse.

The server checks the character’s location and completed quest records on login and on world ticks. Unlocks survive logout. The client reports the current track after the audio worker successfully opens it. Playback requires a local cache, a soundfont and a sound device. The catalogue does not need an audio device.

## Data checked against revision 530

The reference revision is 2009Scape commit `88f3482b0f86f9d8e22bab6172950c664d512d33`. The two location tables under Server/data/configs give 643 distinct regions and 15 special zones. Overlapping special zones follow table order. An unmapped tile uses the default playback track without unlocking it. The native routes grant quest tracks on completion, including themes associated with intermediate scenes in the reference.

The client reads archive IDs from the index 6 reference table and joins index 17 enums 1345 and 1351 by button number. In this cache, 633 buttons resolve to 612 distinct files. Only 576 of the 668 files have a nonblank title in this mapping. The title screen has a separate named entry. Missing labels use the file number unless a built-in label is available. The lowercase enum also contains placeholders. Some files have no mapped unlock condition.

The following test reads only the reference tables and enum metadata. Set RS2009_CACHE to a local 530 cache directory and run it from the Rust workspace.

    cargo test --locked -p rs2009-client --lib revision_530_catalogue -- --ignored
