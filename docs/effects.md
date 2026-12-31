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

The native server supplies positional audio for all 41 shipped combat spells: sixteen standard elemental spells, six curses, Bind/Snare/Entangle and sixteen ancient spells. Each cast sends one index-4 effect from the caster's tile. Each impact sends one from the target's current tile one server tick before damage. Both events use radius eight, one repetition and a delay of 20 client cycles (400 ms), following CombatSpell.playGlobalAudio and ContentAPI.playGlobalAudio in the local reference. Recipients are online sessions within eight tiles on the source plane at emission time. Native sessions receive opcode 131. The RT4 adapter translates those events into the original chunk-position opcode 26 and area-sound opcode 97. The Rust RT4 client accepts standalone and enclosed area-sound records. The client applies Manhattan distance attenuation and rechecks its listener position and plane after the explicit and intrinsic sound delays. The caster receives the same single event as any other listener; a separate silent spell-animation event prevents duplicate generic animation audio. An absent index-4 definition stays silent.

Native spell damage resolves after 2 + ceil(Euclidean tile distance / 2) server ticks, with one additional tick for Blitz spells. The impact retains the target selected at launch, even if the caster moves or changes targets. A moving target changes the impact's source tile and recipients. Target death, respawn, removal or incarnation replacement suppresses an outstanding impact; caster death, logout or disconnect cancels pending hits. Already emitted sound requests finish independently, as in the reference sound queue. Simultaneous lethal hits share the normal death and loot path once. Spell XP and launch-time effects keep their existing timing. Native combat has no separate accuracy result: damaging zero rolls use splash effect 227; pure curses and Bind retain their normal effect sound. RT4 sessions retain the cast animation and receive explicit positional effects through the original zone-audio packets. The RT4 delay field is one byte. Events beyond 255 cycles are rejected without truncation, while all current server spell and NPC event delays fit that field.

Native packets use opcode 131 for positional effects with an 11-byte payload: sound u16, x u16, y u16, plane u8, radius u8, repetitions u8, delay u16 (big endian). Decoding rejects truncated/trailing data, the missing-effect sentinel 65535, planes above three, radii outside 1–15 and repetitions outside 1–7. Opcode 132 carries the silent local spell animation as one u16. The previous opcode-130 combined spell action remains decodable for compatibility; the server emits only the new separate events for combat.

## Verification

The numeric mappings use 2009Scape revision `88f3482b0f86f9d8e22bab6172950c664d512d33`, including DoorHelper, door_configs.json, WoodcuttingListener, dump.seq and the synth debug names. The RT4 client uses the upper three bits of a sequence sound's flags for repetitions and the lower five bits for radius.

Run these commands from the Rust workspace.

    cargo test -p rs2009-client --lib audio::effects
    cargo test -p rs2009-protocol --lib -- sequence_sounds sound_header
    cargo test -p rs2009-protocol --lib packets::
    cargo test -p rs2009-client --lib session::tests::
    cargo test -p rs2009-server --lib world::magic::tests

The tests use generated oscillator definitions and a synthetic cache. They verify event selection, missing-file fallback, delayed playback, frame sounds after six seconds, noise, filter gain, gate intervals, loops, resampling and volume. Gathering fallbacks preserve the original sequence's two loop repetitions. Spell tests check all 41 combat cast/impact pairs, splash selection, pure curse and Bind effects, diagonal Euclidean distance, the extra Blitz tick, delays beyond 255 client cycles, packet validation, native server emission, missing-file silence and explicit effect repetitions. Positional tests cover caster/near/far/wrong-plane recipients, target and listener movement, source capture, delayed onset, mute/reset, pending limits and projectile invalidation.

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

Utility spells continue to use their animation sound metadata. The explicit combat spell audio path needs broader original-cache and audible playback verification. The actor runtime now schedules individual frame sounds, applies action priority and cancellation, and supports positional remote-player sequence sounds from Nearby snapshots. Returning to the menu or accepting a new login clears pending action and independent sounds. Its timing, transport limitations and verification are documented in effects-runtime.md. NPC combat events and native action frames are covered in npc-audio.md. RT4 NPC action-mask emission and exact original NPC combat cadence remain separate transport and combat limitations. The shipped sound-set acceptance criterion in issue #64 was verified and closed after publishing cc75b4d and passing the complete server rerun. Audible hardware validation remains unperformed.

## NPC and RT4 verification in this batch

The source-only NPC catalog audit checks all 8,033 original IDs and all five
animation fields. Its 1,536 active sound triples reference 322 distinct effects.
The selected-sector downloader supports --effects for index 4 and --sequences
for animation metadata in index 20. It never selects music indexes 6 or 11.
Reference resources remain outside the repository.

The Java differential harness matched 326 original non-musical effects,
including the 322 configured NPC effects and four Bork frame effects, plus
14 generated cases. All 7,373,180 PCM samples matched exactly. This comparison
exercises the oscillator decoder and synthesis. It does not constitute an
audible device test or a full manual combat session.

Protocol tests validate standalone/enclosed opcode 97 and malformed batches.
Client tests verify transient sound events preserve the source tile and stay
out of scenery and ground-item snapshots. Server tests compare exact opcode
26/97 bytes with AudioPacket.write and UpdateAreaPosition.getBuffer, including
zero delay, maximum radius/repeats, plane/scene bounds and lossless delay checks.
