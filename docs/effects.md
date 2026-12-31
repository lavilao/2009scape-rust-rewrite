# Sound effects

Use the Effects slider in Settings for gathering, combat and nearby doors. Music and its level-up jingles have separate controls. The effects worker reads the installed cache and queues up to 50 pending sound requests. Started voices finish independently
of the pending-request limit. An unavailable audio device leaves gameplay running silently.

Local action animations use their frame timings and sound choices from the cache. The client looks up each definition in index 4. If an animation has no playable definition, it tries the mapped action or weapon sound ID, then a short synthesized fallback for supported interactions. Native generic attack animations use the equipment-specific sound from the item configuration, including when the cache contains an unarmed sound for that generic animation. A missing music soundfont does not disable effects.

Cached animation sounds follow Player.animate and NpcList.method879. Frame zero plays when the action arrives. The first subsequent frame begins after the first frame length plus one client cycle, and later frames start at cycle one. A delayed RT4 action postpones subsequent frame sounds by the supplied number of 20 ms client cycles while retaining its immediate frame-zero sound. Explicit spell cast and impact effects keep the separate delays supplied by the server.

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

The native server sends an explicit spell action for all 41 shipped combat spells. These include the sixteen standard elemental Strike, Bolt, Blast and Wave spells, six curses, Bind/Snare/Entangle and sixteen ancient spells. This action carries the cast and impact index-4 IDs, one repetition, and both delays in 20 ms client cycles. The cast begins after 20 cycles. The impact sound begins after 20 + 30 × (1 + ceil(Euclidean tile distance / 2)) cycles, with an additional 30 cycles for Blitz spells, following CombatSpell, MagicSwingHandler and CombatPulse in the local reference. The reference queues impact audio one server tick before damage. Native combat has no separate accuracy result, so it cannot distinguish an inaccurate cast from an accurate zero-damage hit, which the reference can play with the normal impact sound. Pure curses and Bind always apply their native effect without HP damage and retain their normal impact sound. The other damaging spells select splash effect 227 on a zero damage roll. These events animate the player once and bypass the generic animation-711 sound. If either original effect is absent from the installed cache, that effect stays silent.

Native spell damage resolves after 2 + ceil(Euclidean tile distance / 2) server ticks, with one additional tick for Blitz spells. The impact uses the target selected at launch, even if the caster subsequently moves or changes targets. Target death, respawn or removal invalidates an outstanding hit, and caster death or disconnect clears its pending hits. Simultaneous lethal hits share the normal death and loot path once. Spell XP and launch-time effects follow the original launch timing. The explicit sound metadata covers the casting player's native session. RT4 sessions retain the cast animation but do not consume the new audio metadata.

## Verification

The numeric mappings use 2009Scape revision `88f3482b0f86f9d8e22bab6172950c664d512d33`, including DoorHelper, door_configs.json, WoodcuttingListener, dump.seq and the synth debug names. The RT4 client uses the upper three bits of a sequence sound's flags for repetitions and the lower five bits for radius.

Run these commands from the Rust workspace.

    cargo test -p rs2009-client --lib audio::effects
    cargo test -p rs2009-protocol --lib -- sequence_sounds sound_header
    cargo test -p rs2009-protocol --lib spell_sequence
    cargo test -p rs2009-client --lib session::tests::spell_action
    cargo test -p rs2009-server --lib world::magic::tests

The tests use generated oscillator definitions and a synthetic cache. They verify event selection, missing-file fallback, delayed playback, frame sounds after six seconds, noise, filter gain, gate intervals, loops, resampling and volume. Gathering fallbacks preserve the original sequence's two loop repetitions. Spell tests check all 41 combat cast/impact pairs, splash selection, pure curse and Bind effects, diagonal Euclidean distance, the extra Blitz tick, delays beyond 255 client cycles, packet validation, native server emission, missing-file silence and explicit effect repetitions.

For a sample-by-sample comparison, install a JDK and use a trusted checkout of the revision above. The script runs the four Java synthesizer classes from that checkout in a temporary directory. It needs no installed cache or audio device.

    python3 tests/synth-diff.py /path/to/2009scape

The Rust decoder matches the Java decoder on 2,360,716 signed 8-bit PCM samples across 14 generated effects and 50 original non-musical index-4 definitions. The generated cases cover four waveforms, pitch and volume modulation, gates, delayed oscillators, echoes, overlapping instruments, clipping, short durations, a 6.5-second instrument, a 65-second start offset, fixed filters and swept filters. This comparison ends before device resampling, variant selection and mixing multiple effects. Instrument duration is bounded by the Java synthesizer's 220,500-sample work buffer. A sound's start offset and its animation timeline can extend beyond that duration.

To repeat the comparison with authorized local effects, add their directory.

    python3 tests/synth-diff.py /path/to/2009scape --effects /path/to/effects

The optional reference downloader requests only the HUD sprite groups, font metrics and named non-musical action effects listed in its source. It checks HTTP 206 and the exact Content-Range header before reading any sector. Its sparse dat2 output contains holes for unrequested sectors. It does not request music groups. The recorded validation used 117,520 selected dat2 bytes, including the expanded footer sprite set.

    python3 tests/test-cache-hud-effects-fetch.py
    python3 tests/cache-hud-effects-fetch.py /path/to/2009scape /tmp/rs530-hud-cache
    RS2009_CACHE=/tmp/rs530-hud-cache cargo test -p rs2009-client --lib audio::effects::tests::original_action_effects_render_from_cache_without_procedural_fallback -- --ignored --exact

The real-cache test checks all configured weapon sounds plus doors, tree felling, gathering, cooking and special attacks. Each selected action must produce the corresponding decoded original effect without the procedural fallback.

The source-metadata audit reads the ten pinned Java spell classes from an existing
checkout or an extracted source directory. It verifies their SHA-256 digests and
compares every combat spell with the native catalog. It reads no audio assets.

    python3 tests/spell-audio-audit.py /path/to/2009scape
    python3 tests/test-spell-audio-audit.py

## Remaining fidelity work

Utility spells continue to use their animation sound metadata. The explicit combat spell audio path needs broader original-cache and audible playback verification. The actor runtime now schedules individual frame sounds, applies action priority and cancellation, and supports positional remote-player sequence sounds from Nearby snapshots. Returning to the menu or accepting a new login clears pending action and independent sounds. Its timing, transport limitations and verification are documented in effects-runtime.md. Positional spell audio for nearby players, NPC action sounds and the remaining original sound definitions still require work. Issue #64 remains open.
