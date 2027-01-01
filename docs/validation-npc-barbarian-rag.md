# NPC impact, Barbarian and Rag integration

Integrated on January 1, 2027 through source commit d263a99. All completed
implementation and review changes in this batch are committed on main.

## Integrated changes

| Author work | Main commits |
| --- | --- |
| Persistent primary/secondary impact FIFO per NPC life | a94a655 |
| Retain successful quest deaths through the final prepared impact | 8578c7f |
| Measured journal pagination, lethal whirlpool death and reward overflow checks | 7847510 |
| Independent Rag and Bone Man collection, preparation, submissions and saved boiler | 61fc53a |
| Combined fixture preparation and test-module access fixes | 6752b34, 05cc621 |
| Original Digsite journal object contract | 0f95439 |
| Delayed quest cleanup and Rag quest-point expectations | d263a99 |

NPC impact tests cover the real world tick, shared poison/combat FIFO, idle
drain, current health, four successful quest deaths, delayed transformations,
forced index reuse and departures. Successful deaths remain until their final
impact and death frames are prepared. Actual departure still cancels the old
life immediately.

Barbarian tests cover every measured journal line and page navigation, lethal
and surviving whirlpool damage, combined stack totals and a valid public pyre
reward which must roll back on overflow. The integration preserves existing
Digsite and Golem action cancellation.

Rag and Bone Man uses eight independent collection bits, normal monster kills
with the source one-in-four drop roll, private quest loot, normal shop supplies,
vinegar recipes, persistent boiler timing and exactly-once rewards. Its public
route regression covers reverse-order submissions, relogins and 1x/3x XP rates.
The pinned source pays two quest points. Legacy completed saves retain their
earned balances. The dependency fixture now reaches 147 points before WGS,
whose original 270-point gate remains unchanged.

## Verification

| Check | Result |
| --- | --- |
| Complete client library | 288 passed, 26 ignored |
| Complete database library | 40 passed |
| Complete protocol library | 186 passed, 7 ignored |
| Combined adventure, NPC and RT4 server filter | 237 passed, 4 stale expectations failed |
| All four corrected server expectations | 4 passed |
| Complementary server selection | 373 passed, 2 ignored, 1 Draynor merchant failure |
| Corrected Draynor region and full Rag selection | 13 passed |
| TCP integration | 26 passed |
| Workspace documentation targets | Passed |
| Local map-location inspection example | 1 passed |
| Original Java NPC byte-reference harness | All 11 fixtures matched |
| Offline selected collision/map/HUD fetcher and NPC metadata tests | 42 passed |
| Formatting and whitespace | Passed |

The first combined compilation found an out-of-scope client test enum and a
private server helper access in new tests. Commit 05cc621 corrects both.
The next run found two Lost City tests expecting removal before the final
prepared death frame, a Nature Spirit departure test expecting an unnecessary
corpse, and the dependency fixture expecting the old one-point Rag reward.
Commit d263a99 checks the explicit new tick boundary, restores immediate
actual-departure cleanup and expects 147 points. All four rerun tests pass.
These changes affect tests and documentation. The 237 other selected tests
already passed against the same production implementation.

The complementary server run found one real integration defect. Regional town
metadata still placed Fortunato at 3084,3250 while the original Rag actor uses
3085,3251. Commit d8524a4 aligns the town lookup with the source spawn and adds
an explicit contract regression. All 13 region/Rag tests pass after that fix,
including trade in every town and the complete public collection route.
The complementary run otherwise passed 373 tests with two ignored. All 26 TCP
tests and all documentation targets passed. Together the server selections and
reruns cover 616 passing server library cases and two ignored cases. This is
aggregate coverage across batches, with the failures and corrections above
retained explicitly.

Logs in the validation directory retain every failed attempt and rerun.
They are integrated-npc-barbarian-rag.log,
integrated-npc-barbarian-rag-rerun.log,
integrated-batch-four-recheck.log,
npc530-reference-integrated-batch.log, offline-integrated-batch.log,
integrated-batch-remaining.log and
integrated-fortunato-region-rag-recheck.log.

The preceding full workspace run began at d25c9f3 and passed 598 server tests,
286 client tests, 26 TCP integrations and the save/configuration/documentation
targets. It exited 101 on the obsolete Digsite protocol contract. The complete
protocol library above verifies that correction. A full workspace pass for
that stage of the integration batch was not yet available.

## Complete workspace checkpoint at ff3b42b

The subsequent complete workspace run validated source commit
ff3b42bd19283acf3e9c77bba2744aa26d0a5189 with no source changes during the run.
It exited successfully with WORKSPACE_EXIT=0. The command used cargo test
--locked --workspace --no-fail-fast under the shared Cargo lock, the existing
target directory and the established bcrypt/blowfish test optimizations.

| Target | Result |
| --- | --- |
| Client library | 288 passed, 26 ignored |
| TCP integration | 26 passed |
| Configuration | 14 passed |
| Database library and integration | 40 and 7 passed |
| Protocol library | 189 passed, 7 ignored |
| Native boiler anchor contract | 1 passed, 1 original-cache check ignored |
| Server library | 617 passed, 2 ignored |
| Documentation targets | All passed |

Across every target the run passed 1,182 tests and ignored 43 optional cases.
Its log is workspace-original-anchor.log in the validation directory. The
explicit original-boiler reference and collision checks also passed in the
separate batch documented in validation-rag-boiler-map.md. The historical
failed attempts above remain recorded and are superseded by this successful
combined run for the specified source commit.

## Remaining acceptance

Rag wish-list progression and additional events are unsupported by the pinned
main-quest implementation. Its boiler uses a stateful native menu at the
verified original anchor. Barbarian pages and some potion effects remain incomplete. Native
journal text is summarized, full original-map walking routes remain unverified
and no captured original-client session was replayed frame-identically.
The broad regional and exact-530 issues remain open. The integration inventory
maps historical author commits to their actual main commits.
