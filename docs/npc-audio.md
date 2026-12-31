# NPC combat audio

Native NPC combat uses explicit server events. NPC snapshots, HP percentages,
visibility changes and respawns produce no inferred sounds. The metadata catalog
contains all 8,033 NPC IDs from revision
88f3482b0f86f9d8e22bab6172950c664d512d33, including quest and instance actors.

The combat_audio order is attack, hurt, death. There are 1,545 configured
triples, including nine all-zero triples; 1,536 NPC types have an active sound.
The catalog contains 322 distinct positive sound IDs. Missing values remain
absent. Audio zero is silent. Animation zero is an explicit reset (wire 65535),
not sequence zero. The five original animation fields are preserved separately.

Attack sounds occur when a retaliation swing is accepted, even when the damage
roll is zero. Melee/ranged impacts request the NPC defence sequence even on a
zero hit. A positive damage, explicit spell splash, or pure spell effect emits hurt; a lethal impact
then emits death before NPC removal or quest teleport hooks. Both ordinary and
poison death paths use the dying incarnation's generation, before incrementing
it for invalidation. Poison ticks do not emit hurt sounds. Death by poison does
not require a connected poison owner. Familiar assistance returns an explicit
hit result, so its attack sound and the victim's hurt/defence events do not
come from observing HP differences.

Direct sounds use positional opcode 131, radius eight, one repetition and zero
client-cycle delay. Their source tile is captured at the event; recipient
selection uses the source plane and Chebyshev distance at emission. The client
applies Manhattan attenuation at sound onset, after intrinsic cache delay.
The generic positional broadcast also supplies RT4 sessions for translation by
the RT4 writer. Spell sounds retain their separate 20-cycle explicit delay.
Already emitted positional requests survive movement, removal and animation
replacement. Missing installed sound definitions remain silent.

NPC action events use opcode 133: index u16, NPC ID u16, incarnation u64,
sequence u16, delay u8, source x/y u16, plane u8 and death bool. The server
supplies metadata for accepted attacks, melee/ranged defence, and death. It
sends these actions to native sessions on the source plane within 48 tiles;
RT4 sequence translation remains separate. Sound triples and sequence
frame sounds are independent channels, as in the reference; neither replaces
the other. For example Bork 7133 has no triple, but attack sequence 8754 and
death sequence 8756 have cache frame sounds. All five animation fields reference
1,014 nonzero sequences, of which 23 have frame sounds in the original text
dump; 70 NPC types reference such sequences, and 33 have no sound triple.

## Original source and timing limits

Sources in the pinned repository:

- Server/src/main/core/game/node/entity/npc/NPC.java:659: indexed audio lookup;
  lines 283-313 initialize animations and attack speed.
- Server/src/main/core/game/node/entity/combat/CombatSwingHandler.kt:344:
  attack audio; CombatPulse.kt:417: launch, impact and hurt audio.
- MeleeSwingHandler.kt:65,122 and RangeSwingHandler.kt:203: attack/defence;
  MagicSwingHandler.kt:127 delegates impact visuals to the spell.
- DeathTask.java:42,65,153: death audio, forced animation, duration and guard.
- Server/src/main/core/api/ContentAPI.kt:1152 and
  entity/player/link/audio/Audio.kt:7: global recipients and defaults.
- Client reference/client/src/main/java/rt4/Protocol.java:3040,3381:
  explicit animation masks, priorities and replay modes;
  NpcList.java:536 and SoundPlayer.java:22,66: frame triggers and audio queue.
- dumps/530/config/dump.seq: original frame/sequence metadata.

The current native melee/ranged damage timing and retaliation cadence are
unchanged. The original melee handler returns delay one and queues its impact
for the next pulser update, whereas native melee/ranged applies damage during
its accepted combat action. Native retaliation uses the existing fixed
cooldown instead of each NPC's original attack speed. Audio is anchored to
those authoritative native boundaries; this is not a claim of identical
original combat timing.

The original hurt condition is literally estimatedHit != 0. Its magic handler
uses -1 for a miss (MagicSwingHandler.kt:64-72), and CombatSpell.java:109-113
maps that outcome to splash 227. CurseSpells.java:157-161 and
BindSpell.java:104-116 set successful pure effects to -2. Both signed outcomes
satisfy the hurt condition. Native spell audio already defines zero damaging
spells as splash and zero pure curse/Bind spells as normal effects, so an
explicit ImpactOutcome preserves those meanings: Damage(0) melee/ranged is
silent, SpellSplash and SpellEffect emit hurt despite unchanged HP. No extra
accuracy engine or HP comparison is introduced. NPC script overrides and special attacks still require their
own explicit events. The native server removes a dying NPC immediately;
client death-action retention must keep its future death frames alive while
ordinary despawn cancels pending actor actions. Sequence frame fidelity and
original-cache/audible validation are separate from the static catalog audit.

## Reproduce and test

The extractor reads local text only. It accepts an original JSON, extracted
source directory, or local Git repository. No cache/audio asset is fetched or
embedded. The JSON SHA-256 is
ebcfda9d783cc0a315ec299dec2e34b1d9fdee5224be434040c2a5f5fc83b5c2.

From the repository root, run:

    python3 rust/tests/npc-audio-audit.py /path/to/local/reference
    python3 rust/tests/npc-audio-audit.py /path/to/local/reference --write
    python3 rust/tests/test-npc-audio-audit.py
    cargo test --manifest-path rust/Cargo.toml -p rs2009-protocol --lib npc_combat::tests
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server --lib world::npc_audio::tests
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server --lib world::summoning::tests
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server --lib world::magic::tests

The audit compares every catalog row and optional field against the pinned
source, verifies its hash, and rejects mutated/truncated output. Regressions
cover attack/hurt/death ordering, zero hits, explicit reset, sequence-only
Bork, pre-increment generations, simultaneous lethal projectiles, poison
without an owner, retaliation cooldown and recipient filtering. Existing
positional runtime tests cover delayed source/listener behavior, mute/reset,
missing definitions and the 50-request queue limit.
