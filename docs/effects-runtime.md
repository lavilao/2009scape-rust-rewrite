# Action sound runtime

Action playback in audio/effects/runtime.rs uses the existing ActionSequence
state machine for replacement priority, same-ID replay modes, delay, movement
interruption and tail replay. Each actor has a separate playback clock. Sequence
frame sounds are individual decoded clips, not one PCM buffer containing the
whole future animation. Frame zero fires when a new/restarted action is accepted,
even with a delay. Later frame entry follows 20 ms cycles, the strict first-frame
boundary, and the sequence's rewind/count limits.

An accepted replacement, clear (65535), mode-one movement interruption or remote
departure removes future frame triggers. A lower-priority replacement leaves the
current action intact, including during delay. Same-ID mode zero leaves playback
unchanged, mode one restarts it and mode two only resets the replay count. Playing
one-shots finish naturally after cancellation. All 41 shipped combat spells
supply separate positional cast and impact events with their own delayed voices.
The server emits the cast at launch and the impact at PendingHit.at - 1 after
checking the caster and target incarnation. The impact uses the target's current
tile and selects current nearby listeners. Death/despawn/replacement and caster
logout/death suppress impacts that have not yet been emitted. Once emitted,
a location sound is independent of actor movement, action replacement and
clearing. A separate silent spell animation prevents duplicate local sequence
audio. The previous combined SpellSequence event remains supported by the client
for compatibility, but the native server no longer emits it for combat.
Weapon-specific and missing-cache fallback sounds retain their prior samples and
initial delay; the pending fallback belongs to its actor and can be cancelled.

RemoteSequence and RemoteSequenceDelayed resolve names through Nearby snapshots.
Snapshots update positions, supply movement interruption and remove departed
actors. A remote sound needs actual sequence sound metadata. Radius zero is
local-only. Positional sounds require the listener's plane and use the original
Manhattan attenuation: tile distance is max(abs(dx) + abs(dy) - 1, 0) and gain is
max(radius - distance, 0) / radius. The source tile/plane is captured at frame
entry, as in the original request queue. The listener position/plane and distance gain are evaluated when the
request starts, after the intrinsic SynthSound.getStart delay; movement during
that delay can bring the listener into or out of range. Instrument offsets and
valid loop-start metadata determine getStart in 20 ms ticks, independently of
any silence caused by envelopes/gates. The existing effects-volume
control applies to both local and positional sounds. Muting skips future triggers
while continuing to apply action controls, preventing stale actions on unmute.
Explicit positional events use the same pending queue and distance function,
including for the caster; there is no self-only gain override when radius is
nonzero. Their source tile is captured at server emission, with the listener
resolved after the packet's explicit delay plus SynthSound.getStart (20 cycles
for combat spell effects, zero for direct NPC combat effects). No nearby actor
or NPC animation/HP inference is needed. A missing effect definition is silent.
A queued request that reaches its start time while muted is discarded. Unmuting
before a queued request is due still allows it to start normally.

Cache reads and synthesis stay on the worker. Control messages use a lossless
channel, so a full sound-request burst cannot discard cancellation/movement.
The output queue remains bounded to 1024 frames; PCM already handed to the device
cannot be recalled, so cancellation has that existing output-buffer latency.
The original 50-slot cap applies to pending requests (including explicit and
intrinsic delays). Starting or dropping a request frees its slot. Playing voices
finish independently and do not block later requests. No music assets or playback
paths are involved.

## Source coverage and limits

The inspected reference is commit 88f3482b0f86f9d8e22bab6172950c664d512d33:
Player.animate, NpcList.method879, PathingEntity.move/method2683, and
SoundPlayer.playSeqSound/loop under Client reference/client/src/main/java/rt4/.
The native transport exposes player action IDs/delays, remote names, tile
snapshots and explicit positional combat spell effects (radius eight). Reference
CombatSpell.java emits playGlobalAudio at caster/target locations with delay 20;
ContentAPI.kt selects getLocalPlayers(location, radius), with Audio's default
radius eight. AudioPacket.java encodes location requests through zone opcode 97.
Native sessions receive opcode 131. RT4 sessions receive original areaSound
opcode 97 with zone-base
opcode 26, translated to the same PositionalEffect runtime by the Rust RT4
client. This covers direct spell and NPC positional sounds. Native NPC actions
use opcode 133; original RT4 NPC animation masks remain unimplemented.
It does not expose interpolated fine coordinates, queued-before-action movement
counts, forced-movement cycle bounds, remote equipped weapon IDs, original RT4
NPC action masks or general spot-animation sound triggers. Consequently this implementation does
not claim those paths or exact fine-coordinate attenuation. The plane check uses
the explicit native snapshot plane; the reference sound queue itself stores no
plane and relies on the client's visible actors. Missing sequence metadata also
means priority/replay/movement settings are unknown: existing player fallback
requests use default priority, restart on repeat, and cancel on new movement;
NPC requests remain silent and use the empty sequence defaults. Alternatives retain the
existing deterministic variation selection, rather than the reference's random
selection per trigger. The transport has one effects slider, rather than separate
original sound-effect/ambient sliders. Device-free synthetic tests cover scheduling
and spatial rules; they do not assert unavailable network data.

Action priority/same-ID acceptance occurs before frame-clip preparation. A
rejected lower-priority request or same-ID mode-zero/mode-two request performs
no effect reads or synthesis; mode two still resets the existing replay count.

## Native NPC actions

Opcode 133 carries an explicit NpcSequence: index, NPC type, u64 life generation,
sequence ID, client-cycle delay, source tile/plane and death flag. Its decoder
requires exactly 21 payload bytes, plane 0..3 and a boolean death flag. Sequence
65535 clears the action. A matching visible NPC snapshot establishes identity;
HP, appearance, NpcList, NpcUpdate and NpcRemove never select combat actions or
sounds. The ordinary NPC movement pose runs independently while an action is
absent or delayed. The audio worker and visual playback share ActionSequence's
priority, same-ID replay 0/1/2, clear and movement-interruption rules.

Actor::Npc uses the complete (index, NPC type, generation) identity. Snapshots
update live source tiles and deliver movement interruption. Morph, ordinary
visibility departure, newer generation and session reset cancel future frame
triggers. A living NPC can return to visibility with the same generation and
receive fresh explicit actions. Retired death lives and older generations cannot
restart after index reuse. Entered frame requests keep their captured source and
intrinsic delay, like other requests already in SoundPlayer's queue; playing
voices finish independently. Explicit server positional effects remain separate
and can coexist with frame sounds, including a lethal hit's direct hurt and death
effects.

An accepted death action retains its original life/type/tile and animation after
the server immediately removes the gameplay NPC. This corpse has no click target
or HP label. Both visual and audio timelines finish with the original sequence,
and have a hard maximum of 30 server ticks (18 seconds), including any action
delay, to bound looping or unusually long metadata. Snapshots cannot drag the
corpse's sound origin. Reappearance/index reuse clears its remaining frame
triggers; disconnect, relogin and explicit reset clear all corpse state.

NPC frame effects require actual cache sequence sound metadata and index-4
synth definitions. Missing definitions and radius-zero sounds remain silent;
there is no human/procedural fallback for NPCs. Radius greater than zero uses the
NPC tile at frame entry, the existing intrinsic delay, listener-at-onset plane
check and Manhattan attenuation. The textual Bork proof is the original dump's
seq_8754 (sound8=4527, sound10=4528, radius 10) and seq_8756
(sound9=4520, sound16=4515, radius 15). The dump displays loops as 2; original
index-20 bytes store packed loops=1 for these effects, which plays once. The
dump's animation-frame _f suffix is one-based (f120 stores frame index 119),
while animation group IDs remain unchanged. Sound suffixes are already
zero-based, unlike the dump's frame1/delay1 numbering: opcode 13 reads sound
entries at array indices 0..count. Thus sound8 fires on frame index 8 (the ninth
frame), after 25 client cycles with Bork's three-cycle attack frames, and sound9
on death frame index 9 after 28 cycles. Device-free tests encode this metadata in
a synthetic JS5 cache, decode it through DiskCache, and compare the production
runtime PCM with the expected frame timings and attenuation. Optional tests also
compare all Bork frame IDs, lengths and sound metadata with authorized original
index-20 bytes, and replay the four original non-musical index-4 effects through
the production runtime. NPC action clocks advance in both 2D and 3D views so
switching view mode cannot revive a stale corpse.
