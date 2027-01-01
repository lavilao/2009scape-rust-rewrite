# Revision 530 NPC masks and Warriors’ Guild validation

Verified on January 1, 2027 against main commit 4468266 and the integration
changes in this batch. The pinned Java and Kotlin source revision is
88f3482b0f86f9d8e22bab6172950c664d512d33.

## Completed checks

The Java reference script matched all eleven committed packet fixtures. The
protocol RT4 test filter passed 28 tests with one existing real-cache test
ignored. The final server filter passed 17 tests with no failures, covering
retained actions, death lifetime, generation reuse, queued simultaneous deaths,
sequence priority and replay, native-to-RT4 delivery and guild eligibility.
The guild regressions cover public object actions, once-only unlock snapshots,
persistence, both independent level-99 gates, temporary skill changes, missing
objects and rejected locations. Formatting and whitespace checks are included
in the integration checks.

The first parent server compile reused an outdated database artifact from a
different worktree. Rebuilding the database resolved the compile errors. The
subsequent server regression commands completed successfully. Shared target
artifacts must be invalidated when switching worktree source versions.

An independent review found two transport problems. Processing one death could
retire another actor before its queued notification arrived, and biased Tokio
selection could starve notifications or snapshots. Both were corrected. The
new regression delivers two real poison deaths with a preceding snapshot.
A second independent static review confirmed both corrections and found no
additional actionable defects.

## Commands

The focused commands use CARGO_TARGET_DIR=/tmp/rs-troll-target,
CARGO_BUILD_JOBS=2, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0 and
CARGO_PROFILE_TEST_DEBUG=0. Cargo also receives the existing bcrypt and blowfish
package optimization overrides.

~~~sh
bash rust/tests/npc530-reference.sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
git diff --check
cargo test --manifest-path rust/Cargo.toml --locked \
  --config 'profile.dev.package.blowfish.opt-level=3' \
  --config 'profile.dev.package.bcrypt.opt-level=3' \
  -p rs2009-protocol --lib rt4::
cargo test --manifest-path rust/Cargo.toml --locked \
  --config 'profile.dev.package.blowfish.opt-level=3' \
  --config 'profile.dev.package.bcrypt.opt-level=3' \
  -p rs2009-server --lib -- rt4::npcs world::npc_audio world::region::guild
~~~

## Remaining limits

This batch does not establish issue 105 acceptance. Explicit runtime NPC hit
and forced-chat events, additional masks and a captured original-client session
remain pending. No graphical original-client playthrough was performed.

The guild change adds an original source-backed metadata unlock. Existing
native door geometry fallback remains in use without a terrain reference.
The jukebox now has 502 named entries with native unlock rules, while its full
catalog and remaining source gaps are documented separately. No music assets
were fetched or generated.

A final whole-workspace run is required after merging the independently
integrated quest changes. The focused results here do not claim that run.
