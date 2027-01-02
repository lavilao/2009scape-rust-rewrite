# Branch integration and preservation, January 2, 2027

Baseline main: `96b338229536ad3cacf6c566bb9b266c6bc07c61`. Inventory: 41
local branches and two tags; 35 registered worktrees including main. The 18
author branches outside main ancestry contain 25 author commits. Their
implementations are already in main through cherry-picks or adapted integration
commits. No additional production change was found in those author branches.

## Evidence and merge decision

The 25 author/integration pairs in
[subagent-integration-status.md](subagent-integration-status.md) were rechecked
using `git cherry`, `git range-diff <author>^! <integration>^!`, and comparison
of added and removed patch lines with context and indentation excluded. Every
integration commit is an ancestor of baseline main. Differences in author
patch content are combined quest-ID exclusion sets, accumulated site dispatch,
Barbarian journal item actions and Rag/Digsite source-object assertions. These
retain the independently integrated quests. Remaining range differences are
context from concurrent integrations; the action-sound integration also adds
a pending-reset assertion.

An explicit `ours` merge reconciles only these 18 author histories, retaining
the complete baseline tree. This records previously delivered work and keeps
the author commits reachable without undoing subsequent fixes. It introduces
no new quest, gameplay or protocol behavior. The merge tree must equal baseline
main exactly. No branch or tag is deleted or force-pushed.

The five emergency snapshots remain separate archival branches. Their parents
are historical worktrees; they are not five outstanding production patches.
Their added files and regression assertions were checked against baseline main:

* The two original NPC-mask snapshots contain the original codec, Java harness
  and fixtures now tracked in main. Their old actor-call signature was expanded
  for queued deaths; biased selection was replaced with fair selection.
* The later NPC-mask review includes the retirement guards already integrated.
  Main extends those guards with pending world-impact FIFO handling. The old
  sequence-only event test now also receives explicit hit events.
* The Golem snapshot's two regressions are present; the combat boundary check
  also covers Digsite and Tribal Totem in main.
* The Nature Spirit snapshot's Wield action, public shop, furnace fallback and
  supply regression are present. Main explicitly qualifies the shared
  `crate::world::smelt_backpack` call.
* The obsolete mask integration note references a pre-integration three-argument
  Zones call. Main retains the authenticated call protecting private crest loot.

These snapshots are retained rather than replayed over later implementations.
The original five working directories remain untouched.

## Preservation and verification

All 41 original branches and both tags were published under their original
names to `lavilao/2009scape-rust-rewrite`. Independent temporary copies in
`lavilao/df-ai` under `backup/2009scape-2027-01-02/` remain intact. These are
separate Git histories; no df-ai project history is merged into this repository.

After publication, `git ls-remote` independently verified all 43 refs in each
repository: original non-main hashes match the saved ref inventory, and both
main destinations contain audit commit `246e4f5abf471ed78b268e5e5a32291de5122799`.
Five fresh temporary-index comparisons also confirmed that each emergency
snapshot still exactly matches its original working directory, without changing
those directories or their real indexes.

Merge `837626ff763f427003271f756118da10fe381d27` has the original main
and all 18 author tips as parents. Its tree is exactly the baseline tree
`1e8eda3397e2f6ab6615ffe667b0d8341282cc4c`, verified with `git rev-parse`.
All 36 original non-snapshot branch tips are now ancestors of main.

`cargo fmt --all -- --check`, `git diff --check` and all 11 Java NPC reference
fixtures passed. The complete locked workspace run finished with exit 101:
1,250 tests passed, one failed and 61 optional tests were ignored. All
documentation targets passed. Package results:

| Target | Passed | Failed |
| --- | ---: | ---: |
| Client library | 298 | 0 |
| Native TCP integration | 26 | 0 |
| Configuration | 14 | 0 |
| Database | 40 | 0 |
| Launcher | 7 | 0 |
| Protocol library | 212 | 0 |
| Protocol native-anchor integration | 3 | 0 |
| Server library | 650 | 1 |

The failure is `world::tests::npc_death_drops_ground_items_and_frames` at
`rust/crates/rs2009-server/src/world.rs:9260`, with assertion
`the Man should die eventually`. This run does not establish its cause or
repeatability. No Rust, Cargo or CI files changed from baseline main during
this reconciliation, verified with `git diff 96b3382 HEAD -- rust .github`.
The failure is retained explicitly; no passing whole-workspace claim is made.
At the user's rescue cutoff, no further fix or test run was started. Seven
broad rewrite issues retain their acceptance work and remain open.

Reproduction from the repository root (Rust 1.101.0, Cargo 1.101.0):

```sh
env CARGO_TARGET_DIR=/tmp/rs2009-rescue-validation CARGO_BUILD_JOBS=2 \
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  flock /tmp/rs2009-cargo-worktrees.lock \
  cargo test --manifest-path rust/Cargo.toml --locked --workspace --no-fail-fast \
    --config profile.dev.package.blowfish.opt-level=3 \
    --config profile.dev.package.bcrypt.opt-level=3 \
    --config profile.test.package.blowfish.opt-level=3 \
    --config profile.test.package.bcrypt.opt-level=3
```

The full output is preserved in compressed form at
`docs/validation/rescue-2027-01-02-workspace.log.gz`. This records the completed
run, including the failure, without depending on the expiring Codespace.

## Original refs at audit time

The counts below precede ancestry reconciliation; a nonzero count does not
mean absent functionality. Full saved ref names and hashes are retained in
[integration-2027-01-02-refs.json](integration-2027-01-02-refs.json).

| Branch | Original tip | Commits outside baseline ancestry | Decision |
| --- | --- | ---: | --- |
| `backup/emergency-2027-01-02/t3/exact-530-npc-action-masks` | `7351fa2a5e22` | 1 | archival WIP snapshot; retain separately |
| `backup/emergency-2027-01-02/t3/review-original-530-npc-masks` | `60a22210e6d6` | 1 | archival WIP snapshot; retain separately |
| `backup/emergency-2027-01-02/t3/verify-golem-boundary-and-trade-fixes` | `6f7e40cf49ce` | 1 | archival WIP snapshot; retain separately |
| `backup/emergency-2027-01-02/t3/verify-nature-spirit-shared-supply-fixes` | `a97b3aae8fbc` | 1 | archival WIP snapshot; retain separately |
| `backup/emergency-2027-01-02/t3/verify-npc-mask-review-fixes` | `63e57116b539` | 1 | archival WIP snapshot; retain separately |
| `main` | `96b338229536` | 0 | already in main ancestry |
| `rust/social-channels` | `e8edbbffa785` | 0 | already in main ancestry |
| `t3/correct-source-backed-kandarin-rewards` | `1557f17939bd` | 4 | previously integrated; reconcile ancestry |
| `t3/deliver-authoritative-npc-hits-to` | `ef0daa941df2` | 1 | previously integrated; reconcile ancestry |
| `t3/exact-530-npc-action-masks` | `9563a3e262b4` | 0 | already in main ancestry |
| `t3/fetch-selected-non-musical-map-reference` | `a4f4539d5e73` | 1 | previously integrated; reconcile ancestry |
| `t3/finish-interrupted-original-golem-quest` | `bfcfe6b892ce` | 1 | previously integrated; reconcile ancestry |
| `t3/finish-interrupted-original-nature` | `32fcfa2f66df` | 1 | previously integrated; reconcile ancestry |
| `t3/implement-independent-barbarian-training` | `253c8a2fb23e` | 2 | previously integrated; reconcile ancestry |
| `t3/implement-original-death-plateau` | `dfadfbcee41b` | 2 | previously integrated; reconcile ancestry |
| `t3/implement-original-heroes-quest-branches` | `e2c406cd82a8` | 1 | previously integrated; reconcile ancestry |
| `t3/implement-original-recruitment-drive` | `5b9b7ef1b6ba` | 1 | previously integrated; reconcile ancestry |
| `t3/implement-original-troll-stronghold` | `070d4bdae875` | 1 | previously integrated; reconcile ancestry |
| `t3/load-selected-scenery-definitions-for` | `eacd7831106b` | 1 | previously integrated; reconcile ancestry |
| `t3/match-original-npc-impact-queue-pacing` | `624668a0aae0` | 2 | previously integrated; reconcile ancestry |
| `t3/port-original-curse-of-zaros-miniquest` | `094c14a1eb19` | 1 | previously integrated; reconcile ancestry |
| `t3/port-original-digsite-quest-stages-and` | `b75f464e9f9c` | 1 | previously integrated; reconcile ancestry |
| `t3/port-original-jungle-potion-quest` | `620b109d581a` | 1 | previously integrated; reconcile ancestry |
| `t3/port-original-rag-and-bone-man` | `09ab177c2ca3` | 1 | previously integrated; reconcile ancestry |
| `t3/port-original-tribal-totem-quest` | `b4bca470b91d` | 1 | previously integrated; reconcile ancestry |
| `t3/review-action-sound-scheduling-and` | `f3864c5a3521` | 0 | already in main ancestry |
| `t3/review-corrected-kandarin-rewards-and` | `42ff22cddce1` | 0 | already in main ancestry |
| `t3/review-independent-barbarian-training` | `07443d5a491d` | 0 | already in main ancestry |
| `t3/review-integrated-jungle-potion-route` | `a117955dc35c` | 0 | already in main ancestry |
| `t3/review-integrated-nature-spirit-quest` | `5b9b6fb7ae90` | 0 | already in main ancestry |
| `t3/review-integrated-original-golem-quest` | `25201a9e9bee` | 0 | already in main ancestry |
| `t3/review-original-530-npc-masks` | `4468266fe7ac` | 0 | already in main ancestry |
| `t3/review-original-death-plateau` | `873538c49103` | 0 | already in main ancestry |
| `t3/review-original-digsite-quest-port` | `8b1a09439dbd` | 0 | already in main ancestry |
| `t3/review-persistent-npc-impact-tick-pacing` | `6dbe86b676ae` | 0 | already in main ancestry |
| `t3/review-selected-map-fetching-and` | `b7e861ce1469` | 0 | already in main ancestry |
| `t3/review-selected-scenery-definition` | `6dbe86b676ae` | 0 | already in main ancestry |
| `t3/schedule-and-cancel-original-action` | `88d023120fbc` | 2 | previously integrated; reconcile ancestry |
| `t3/verify-golem-boundary-and-trade-fixes` | `5b9b6fb7ae90` | 0 | already in main ancestry |
| `t3/verify-nature-spirit-shared-supply-fixes` | `5b9b6fb7ae90` | 0 | already in main ancestry |
| `t3/verify-npc-mask-review-fixes` | `4468266fe7ac` | 0 | already in main ancestry |
