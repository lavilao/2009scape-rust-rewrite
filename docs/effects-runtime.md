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
supply explicit cast/impact effects with their own delayed voices. Action
replacement/clearing does not cancel them.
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
The transport exposes player action IDs/delays, remote names and tile snapshots.
It does not expose interpolated fine coordinates, queued-before-action movement
counts, forced-movement cycle bounds, remote equipped weapon IDs, NPC action masks
or general spot-animation sound triggers. Consequently this implementation does
not claim those paths or exact fine-coordinate attenuation. The plane check uses
the explicit native snapshot plane; the reference sound queue itself stores no
plane and relies on the client's visible actors. Missing sequence metadata also
means priority/replay/movement settings are unknown: fallback requests use default
priority, restart on repeat, and cancel on new movement. Alternatives retain the
existing deterministic variation selection, rather than the reference's random
selection per trigger. The transport has one effects slider, rather than separate
original sound-effect/ambient sliders. Device-free synthetic tests cover scheduling
and spatial rules; they do not assert unavailable network data.

Action priority/same-ID acceptance occurs before frame-clip preparation. A
rejected lower-priority request or same-ID mode-zero/mode-two request performs
no effect reads or synthesis; mode two still resets the existing replay count.
