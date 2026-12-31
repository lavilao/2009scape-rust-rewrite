# Sound effects

Use the Effects slider in Settings for gathering, combat and nearby doors. Music and its level-up jingles have separate controls. The effects worker reads the installed cache and mixes up to eight voices. An unavailable audio device leaves gameplay running silently.

Local action animations use their frame timings and sound choices from the cache. The client looks up each definition in index 4. If an animation has no playable definition, it tries the action or weapon ID, then a short synthesized fallback for supported interactions. A missing music soundfont does not disable effects.

| Action | Local index 4 ID when no timeline is available |
| --- | --- |
| Open or close a wooden door | 62 or 60 |
| Open or close a fence | 67 or 66 |
| Open or close a metal gate | 71 or 70 |
| Chop wood or fell a tree | 3038–3042 or 2734 |
| Mine, fish with a net, or light a fire | 3220–3225, 4990–4995, or 2597 |
| Punch, Puncture, Snapshot, or Quick Smash | 2566, 2537, 2545, or 2715 |
| Equipped weapon | First attack sound from the bundled item table for 305 weapon IDs |

The server transmits object state changes to nearby and distant players. The client plays sounds for doors and falling trees on the current floor within eight tiles. Joining a world, receiving an unchanged object or seeing a tree respawn is silent.

## Verification

The numeric mappings use 2009Scape revision `88f3482b0f86f9d8e22bab6172950c664d512d33`, including DoorHelper, door_configs.json, WoodcuttingListener, dump.seq and the synth debug names. The RT4 client uses the upper three bits of a sequence sound's flags for repetitions and the lower five bits for radius.

Run these commands from the Rust workspace.

    cargo test -p rs2009-client --lib audio::effects
    cargo test -p rs2009-protocol --lib -- sequence_sounds sound_header

The tests use generated oscillator definitions and a synthetic cache. They verify event selection, missing-file fallback, timing, noise, filter gain, gate intervals, loops, resampling and volume.

For a sample-by-sample comparison, install a JDK and use a trusted checkout of the revision above. The script runs the four Java synthesizer classes from that checkout in a temporary directory. It needs no installed cache or audio device.

    python3 tests/synth-diff.py /path/to/2009scape

The Rust decoder matches the Java decoder on 22,439 signed 8-bit PCM samples across 12 generated effects. The cases cover four waveforms, pitch and volume modulation, gates, delayed oscillators, echoes, overlapping instruments, clipping, short durations, fixed filters and swept filters. This comparison ends before device resampling, variant selection and mixing multiple effects. It does not verify the contents of an installed cache. The Rust worker limits a decoded effect to six seconds.
