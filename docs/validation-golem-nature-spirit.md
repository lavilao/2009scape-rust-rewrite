# Golem and Nature Spirit integration validation

The original-stage quest ports were integrated into main on January 1, 2027.
Golem is commit 25201a9 and Nature Spirit is commit 5b9b6fb. Commit 7f5535f
contains the reviewed shared-control and interaction-boundary corrections.
The source reference is 2009Scape revision
88f3482b0f86f9d8e22bab6172950c664d512d33.

## Completed checks

The final focused integration run passed 20 server tests and one client
inventory-controls test. It covers both quest routes, saved state, rewards,
owned ghast combat, supply menus and the newly added regressions. Formatting
and whitespace checks passed before publication.

The Golem review found that combat pursuit could bypass the sealed chamber's
walking guard, and that opening a trade left a delayed gathering action active.
Both paths now enforce the existing quest boundaries. Public regressions verify
blocked pursuit and cancellation for both trading players. A follow-up static
review found no additional actionable defects in these corrections.

The Nature Spirit review found that its supply dialogue intercepted Dommik's
normal shop and ordinary furnace operations, and that the blessed sickle lacked
a secondary Wield action. The normal shop, ordinary smelting and Family Crest
gold operations are reachable through the supply menus. The sickle retains
Cast bloom and gains Wield. Public shop/furnace and client controls regressions
passed. An independent follow-up static review found the three findings resolved.

The final focused commands were run with the cross-worktree Cargo lock held.
Database and crate root timestamps were refreshed inside that lock to invalidate
artifacts left by a different checkout. Builds used the shared temporary target,
two jobs, disabled incremental compilation and debug information, and the existing
bcrypt and blowfish optimization overrides.

~~~sh
cargo test --manifest-path rust/Cargo.toml --locked \
  --config 'profile.dev.package.blowfish.opt-level=3' \
  --config 'profile.dev.package.bcrypt.opt-level=3' \
  -p rs2009-server --lib -- golem nature_spirit
cargo test --manifest-path rust/Cargo.toml --locked \
  --config 'profile.dev.package.blowfish.opt-level=3' \
  --config 'profile.dev.package.bcrypt.opt-level=3' \
  -p rs2009-client --lib nature_spirit_controls
~~~

## Remaining verification

The focused results do not establish a final whole-workspace run. That run must
cover the combined quest batch. No original-cache graphical playthrough was
performed for these quests. Their source ledgers and specific map, scene and
control adaptations are recorded in quests/golem.md and quests/nature-spirit.md.
The wider desert and other-regions issues remain open because their acceptance
covers additional routes and original-map fidelity.

## Whole-workspace findings

The first combined workspace run passed the client library, all 26 TCP tests,
database and configuration suites, but failed two protocol tests and four
server tests. The protocol failures exposed an unsorted quest item catalog,
which is searched by binary search. The server failures exposed the shared
furnace ID being intercepted by the quest-scenery fallback, a duplicate furnace
spawn, and Golem's curator dialogue intercepting The Digsite reference.

The integration correction sorts the existing catalog, preserves furnace
service dispatch, avoids the duplicate seeded furnace, and limits Golem's
curator interaction to the portal investigation stages. The existing public
routes exercise the furnace and scenery regressions. A dedicated curator
regression covers The Digsite before and after Golem completion. The first run
is retained as a failed diagnostic run until a later complete rerun succeeds.
