# Tribal Totem, Curse of Zaros and NPC impact integration

Integration date January 1, 2027. The reference source is the text of
2009Scape revision 88f3482b0f86f9d8e22bab6172950c664d512d33 from
GitLab project 2009scape/2009scape. The similarly named singleplayer project
does not expose this revision through its public file API.

## Integrated changes

Tribal Totem now uses original source stages, persistent mansion progression,
public guide acquisition, four-letter combination controls, delivery and
teleport progression, trapped stairs, upstairs chest and exactly-once rewards.
Its guide respawn is broadcast to connected clients. The journal maps source
stages and saved mansion flags to active map objectives.

Curse of Zaros now persists one of three source paths and six independent
story flags, validates visibility and ghostspeak equipment, awards each ghost's
clothing separately and supports source replacement rules. Physical floor
controls approach their destination before climbing and remain usable under
Tele Block. Spell teleport restrictions remain unchanged.

Applied melee, ranged, delayed magic, familiar and poison impacts now produce
generation-bound notifications. The exact-530 adapter emits primary and
secondary hit masks with source byte transformations. The native client retains
concurrent unexpired hit packets across drawing frames and ordinary animations,
while rejecting duplicates and clearing presentations when an actor life changes.
Private journal transports use 136 and 137, and impact transport uses 138.

The integration retains Jungle Potion, Nature Spirit and Golem save fields,
legacy migrations, scene hooks and generic-framework exclusions. The curator
prioritizes an outstanding Digsite reference. Source curator pickpocketing has
no Golem-stage requirement, which is preserved after the reference is supplied.

## Review and verification

The authors reported 14 focused Tribal tests and 17 focused Curse tests.
The impact author reported 21 server, two protocol and two client tests, plus
11 independent Java reference fixtures. Independent source/test reviews found
and led to corrections for guide respawn visibility, missing map objectives,
distant stair clicks, physical stair use under Tele Block, concurrent hit
replacement and same-life animations clearing visible hits.

The first combined run found an obsolete condensed-island scenery assertion
and a curator stage restriction introduced during earlier integration.
The assertion now excludes the separately tested original Tribal route.
The curator restriction was removed after checking TheGolemQuest.kt lines
226–233 and 397 in the pinned source. Its existing carried-key and case-space
regression is retained.

The final workspace run at 39ff92f was interrupted after all 283 client tests
passed, with 26 ignored, and while TCP tests were still running. Its 11 Java
reference fixtures passed. There is no complete passing workspace result for
this head. The durable local log is
~/.cache/rs2009-validation/combined-final-head.log.

A subsequent focused run at the same head passed all 35 Tribal Totem, Curse of
Zaros and Golem server tests and all four selected island/item protocol tests.
It verifies the previously failing curator and condensed-island assertions,
along with the physical stair, respawn and map-objective regressions. Its log
is ~/.cache/rs2009-validation/combined-push-regressions.log. Formatting and
whitespace checks passed before publication.

## Remaining acceptance limits

The quest ledgers describe curated scenery, summarized dialogue and native
control mappings. A graphical playthrough using complete original geometry
has not been performed. Curse of Zaros still depends on the existing condensed
Desert Treasure representation. NPC impact pacing follows native production
batches, with the original persistent two-impacts-per-tick queue still pending.
An original-client session has not been captured and replayed frame-identically.

These changes advance issues 81, 86 and 105. They do not establish complete
acceptance for those issues or for the remaining rewrite meta issue. Kandarin
still has WGS prerequisite/reward evidence gaps and independent Barbarian
Training work. The jukebox source ledger documents unresolved metadata and
unlock rules. No music archives or MIDI were fetched for this integration.
