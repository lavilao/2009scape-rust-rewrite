# Authoritative NPC hits, revision 530

Source inspection and focused validation: January 1, 2027. Prepared base:

a117955. Source revision: 88f3482b0f86f9d8e22bab6172950c664d512d33,
read as local text from the bare repository /tmp/rs530-source-golem before
an environment restart cleared /tmp. No assets or recordings were fetched.

## Source ledger

* Server/src/main/core/game/world/update/flag/NPCFlags530.kt:
  PrimaryHit 0x40 writes damage p1, type p1neg, health p1sub; SecondaryHit
  0x02 writes damage p1neg and type p1sub. Health is 255 at or above maximum,
  otherwise integer remaining lifepoints * 255 / maximum. Secondary has no
  health field. Wire damage truncates to the source byte width.
* Server/src/main/core/game/world/update/NPCRenderer.kt: opcode 32, retained
  local NPC list and ordered update masks. The existing exact530 codec owns
  list movement, removal, replacement and animation cancellation.
* Server/src/main/core/game/node/entity/combat/ImpactHandler.java:
  applied damage is capped to available HP; ordinary zero becomes MISS (0),
  positive damage NORMAL (1), poison POISON (2); zero poison has no impact.
* Server/src/main/core/game/world/update/UpdateMasks.kt: prepare consumes
  two FIFO impacts, selecting primary then secondary. The health field reads
  the entity's health when preparing its mask.
* Server/src/main/core/game/node/entity/combat/MagicSwingHandler.kt:
  impact only calls the impact handler for estimatedHit >= 0. Native damaging
  spell zero already represents splash (-1), while curse/Bind represents pure
  effect (-2); neither produces a hit mark. Existing signed audio semantics
  and generic defence animation selection remain intact.
* Client reference/client/src/main/java/rt4/Protocol.java, npcCombat:
  primary g1/g1neg/g1sub, secondary g1neg/g1sub; both call addHit, only primary
  refreshes the health bar. Animation is a separate 0x10 mask.

## Implementation and validation

Native opcode 138 carries index, NPC type, life generation, monotonic event
serial, position/plane, primary damage/type, health255 and an optional
secondary damage/type. Opcodes 136 and 137 remain available for the reserved
quest transports. Strict decoding rejects malformed lengths, flags, planes
and unsupported hit types. HP snapshots cannot create these frames.

The actual world combat path produces hits after HP application: player
melee, ranged (including double-hit rolls), delayed magic, follower assists,
and poison ticks. FIFO pairs in the same production batch share one frame;
health reflects the last impact in the pair. Hit notifications precede death
notifications and NPC removal. Duplicate delayed spells cannot damage a dead
or reused life. Poison has no extra hurt/defence audio or animation.

RT4 requires an already observed matching NPC life and type, a currently
matching world record and plane, and both event/current positions in view.
It accepts queued pre-death hits while the matching generation is dead and
the death event has not been accepted. It rejects duplicate serials, stale
lives, departures, replacements and respawns. Hit delivery needs no cache
sequence definitions and never enters the action priority player.

The native client had HP bars but no independent hitsplat transport. It now
decodes explicit hits, checks actor identity and serial, and displays the
primary and secondary values briefly in both software projections. Disconnect
and departure clear hit presentation. This presentation does not claim exact
original sprite placement, lifetime or corpse hit rendering.

Focused regressions cover real melee/ranged damage and blue-zero misses,
delayed magic versus splash/effect, nonlethal and lethal poison, familiar
secondary hits with a shared kill, two queued real poison deaths across a
snapshot, exact masks, cache-independent delivery, stale lives and duplicate
serials. The existing Java harness and protocol fixture regression cover
original transformed bytes, including combined primary/secondary masks.

## Limits

This advances issue 105 and does not establish complete NPC protocol parity.
Impact pairing follows current native production batches rather than adding
a new persistent world impact queue. More than two impacts in a batch produce
further ordered frames immediately; poison and combat are separate batches.
The original server drains at most two impacts per actor per tick, retaining
excess impacts for later ticks. That pacing remains a known difference.

The existing native HP model, accuracy model and current combat scheduling
remain authoritative. No new accuracy roll, projectile travel model, special
attack or unsupported hit type was added. No graphical original-client
playthrough was performed. Native corpse overlays remain governed by the
existing corpse action/definition behavior.

All Cargo commands use flock /tmp/rs2009-cargo-worktrees.lock, touch DB
saves.rs and protocol/server/client lib.rs inside the lock, and set
CARGO_TARGET_DIR=/tmp/rs-troll-target, CARGO_BUILD_JOBS=2, CARGO_INCREMENTAL=0,
CARGO_PROFILE_DEV_DEBUG=0 and CARGO_PROFILE_TEST_DEBUG=0, with bcrypt/blowfish
optimization level 3. No whole-workspace suite is claimed here.

## Focused command results

The server command below passed 21 tests (0 failed, 0 ignored). The Java
reference script passed all 11 committed fixtures. Whitespace checks passed.

~~~sh
bash rust/tests/npc530-reference.sh
git diff --check
cargo test --manifest-path rust/Cargo.toml --locked \
  --config profile.dev.package.blowfish.opt-level=3 \
  --config profile.dev.package.bcrypt.opt-level=3 \
  --config profile.test.package.blowfish.opt-level=3 \
  --config profile.test.package.bcrypt.opt-level=3 \
  -p rs2009-server --lib -- rt4::npcs world::npc_audio combat_assist_requires_multi
cargo test --manifest-path rust/Cargo.toml --locked \
  --config profile.dev.package.blowfish.opt-level=3 \
  --config profile.dev.package.bcrypt.opt-level=3 \
  --config profile.test.package.blowfish.opt-level=3 \
  --config profile.test.package.bcrypt.opt-level=3 \
  -p rs2009-protocol -p rs2009-client --lib -- npc_hit original_java_reference
~~~

Cargo invocations were wrapped in the shared lock and environment described
above. The environment restart removed the shared target, so initial waits
included other worktrees rebuilding their dependencies.

The protocol/client command passed 2 protocol and 2 client tests, with no
failures or ignored tests. Final rustfmt checks on the changed modules passed.
Durable logs:

* /home/codespace/.cache/rs2009-validation/npc530-hits-server.log
* /home/codespace/.cache/rs2009-validation/npc530-hits-protocol-client.log
* /home/codespace/.cache/rs2009-validation/npc530-hits-reference.log

## Integration review

Independent review found that the native client overwrote earlier unexpired hits when multiple packets arrived before drawing. The integration retains each packet during its 1,200 ms presentation window, flattens primary and secondary hits for both drawing paths, and clears old presentations on actor generation changes. The regression covers poison followed by a double strike, duplicate serials, expiration and actor reuse. The final-head client suite passed all 283 tests, including these retention regressions, with 26 ignored. The complete workspace run was interrupted during TCP tests. See docs/validation-tribal-curse-hits.md for the integration checkpoint.
