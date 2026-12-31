# Sound effects

Use the Effects slider in Settings for gathering, combat and nearby doors. Music and its level-up jingles have separate controls. The effects worker reads the installed cache and mixes up to eight voices. An unavailable audio device leaves gameplay running silently.

Local action animations use their frame timings and sound choices from the cache. The client looks up each definition in index 4. If an animation has no playable definition, it tries the mapped action or weapon sound ID, then a short synthesized fallback for supported interactions. Delayed RT4 action masks retain their delay in 20 ms client ticks before playback. A missing music soundfont does not disable effects.

| Action | Local index 4 ID when no timeline is available |
| --- | --- |
| Open or close a wooden door | 62 or 60 |
| Open or close a fence | 67 or 66 |
| Open or close a metal gate | 71 or 70 |
| Chop wood or fell a tree | 3037–3042 or 2734 |
| Mine, fish with a net, or light a fire | 3220–3225, 4990–4995, or 2597 |
| Cook food on a range or fire | 2577 |
| Punch, Puncture, Snapshot, or Quick Smash | 2566, 2537, 2545, or 2715 |
| Equipped weapon | First attack sound from the bundled item table for 305 weapon IDs |

The server transmits object state changes to nearby and distant players. The client plays sounds for doors and falling trees on the current floor within eight tiles. Joining a world, receiving an unchanged object or seeing a tree respawn is silent.

The native server now sends an explicit spell action for the sixteen standard elemental Strike, Bolt, Blast and Wave spells. This action carries the cast and impact index-4 IDs, one repetition, and both delays in 20 ms client cycles. The cast begins after 20 cycles. The impact sound begins after 20 + 30 × (1 + ceil(Euclidean tile distance / 2)) cycles, following CombatSpell, MagicSwingHandler and CombatPulse in the local reference. The reference queues impact audio one server tick before damage. A native zero-damage cast selects splash effect 227. Native combat has no separate accuracy result, so it cannot distinguish an inaccurate cast from an accurate zero-damage hit, which the reference can play with the normal impact sound. These events animate the player once and bypass the generic animation-711 sound. If either original effect is absent from the installed cache, that effect stays silent.

This slice schedules audio only. Native damage, XP and NPC state still resolve immediately in the existing combat tick, so they can precede the delayed impact sound. It covers the casting player's native session. RT4 sessions retain the cast animation but do not consume the new audio metadata.

## Verification

The numeric mappings use 2009Scape revision `88f3482b0f86f9d8e22bab6172950c664d512d33`, including DoorHelper, door_configs.json, WoodcuttingListener, dump.seq and the synth debug names. The RT4 client uses the upper three bits of a sequence sound's flags for repetitions and the lower five bits for radius.

Run these commands from the Rust workspace.

    cargo test -p rs2009-client --lib audio::effects
    cargo test -p rs2009-protocol --lib -- sequence_sounds sound_header
    cargo test -p rs2009-protocol --lib spell_sequence
    cargo test -p rs2009-client --lib session::tests::spell_action
    cargo test -p rs2009-server --lib world::magic::tests

The tests use generated oscillator definitions and a synthetic cache. They verify event selection, missing-file fallback, delayed playback, frame sounds after six seconds, noise, filter gain, gate intervals, loops, resampling and volume. Gathering fallbacks preserve the original sequence's two loop repetitions. Spell tests check all sixteen elemental cast/impact pairs, splash selection, diagonal Euclidean distance, delays beyond 255 client cycles, packet validation, native server emission, missing-file silence and explicit effect repetitions.

For a sample-by-sample comparison, install a JDK and use a trusted checkout of the revision above. The script runs the four Java synthesizer classes from that checkout in a temporary directory. It needs no installed cache or audio device.

    python3 tests/synth-diff.py /path/to/2009scape

The Rust decoder matches the Java decoder on 2,360,716 signed 8-bit PCM samples across 14 generated effects and 50 original non-musical index-4 definitions. The generated cases cover four waveforms, pitch and volume modulation, gates, delayed oscillators, echoes, overlapping instruments, clipping, short durations, a 6.5-second instrument, a 65-second start offset, fixed filters and swept filters. This comparison ends before device resampling, variant selection and mixing multiple effects. Instrument duration is bounded by the Java synthesizer's 220,500-sample work buffer. A sound's start offset and its animation timeline can extend beyond that duration.

To repeat the comparison with authorized local effects, add their directory.

    python3 tests/synth-diff.py /path/to/2009scape --effects /path/to/effects

The optional reference downloader requests only the HUD sprite groups, font metrics and named non-musical action effects listed in its source. It checks HTTP 206 and the exact Content-Range header before reading any sector. Its sparse dat2 output contains holes for unrequested sectors. It does not request music groups. The recorded validation used 110,760 selected dat2 bytes.

    python3 tests/test-cache-hud-effects-fetch.py
    python3 tests/cache-hud-effects-fetch.py /path/to/2009scape /tmp/rs530-hud-cache
    RS2009_CACHE=/tmp/rs530-hud-cache cargo test -p rs2009-client --lib audio::effects::tests::original_action_effects_render_from_cache_without_procedural_fallback -- --ignored --exact

The real-cache test checks all configured weapon sounds plus doors, tree felling, gathering, cooking and special attacks. Each selected action must produce the corresponding decoded original effect without the procedural fallback.

## Remaining fidelity work

Ancient, curse, binding and utility spells still use animation-based sound selection. The standard elemental spell audio path needs broader original-cache and audible playback verification. Delayed combat damage and positional spell audio for nearby players remain open, so this slice does not establish revision-530 spell audio parity. Remote-player action sounds, animation cancellation and priority changes also need end-to-end playback verification. Issue #64 remains open for these gaps.
