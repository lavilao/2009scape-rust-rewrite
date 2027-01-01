# Tribal Totem source acceptance audit

Baseline: 2009Scape 88f3482b0f86f9d8e22bab6172950c664d512d33.
Audited and implemented January 1, 2027. The full source ledger and native
mapping limitations are in [tribal-totem.md](tribal-totem.md).

| Acceptance area | Implementation |
| --- | --- |
| Original stages | Native quest 39 now uses 0,10,20,25,30,35,100; condensed guide/crate/stair/cabinet route removed. |
| Public supplies | Source guide ground spawn, readable four-spread book, source crate label recovery and carried-label use. |
| NPCs and travel | Source actor IDs/spawns, employee delivery and delayed Cromperty teleport with source destinations. |
| Mansion | Four independent wrapped code controls mapped to menus, wrong-code sewer fall, saved door unlock, base-level stair investigation, unchecked trap fall and plane-1 climb. |
| Chest | Real closed/open IDs and open/search/close actions; carried totem at stage 35. Shared transform, with per-player last-action journal flag. |
| Rewards | Atomic carried-totem exchange for five cooked swordfish, once-only 1 QP and 1,775 Thieving XP; flags cleared at completion. |
| Persistence | Saved book/door/stair/chest state, DB defaults, client snapshot and source journal; preserve legacy completion, reset partial condensed progress once. |
| Interaction guards | Current dialogue, origin/range/plane, stage, live actor/spawn/generation, scenery availability and backpack requirements checked before mutation. Pending casts cancel on incompatible actions. |
| Scene fidelity | NPC and guide coordinates verified in pinned text configs. Scenery coordinates are curated native placements; cache parity is explicitly not claimed. |

Focused validation passed January 1, 2027: 11 server tests, one DB save test,
one protocol catalog/strict snapshot test and one client journal/session test
(14 passed, zero failed). The server tests exercise the public source route,
all reward quantities, full-pack rollback, carried supplies, banked duplicate
prevention, relog flags, legacy migration, per-letter wrong codes, unchecked
stairs, delayed cast cancellation, stage/range/plane/generation guards and
sealed-scene movement rules. The command completed with exit 0:

    flock /tmp/rs2009-cargo-worktrees.lock bash -c 'touch rust/crates/rs2009-db/src/saves.rs rust/crates/rs2009-protocol/src/lib.rs rust/crates/rs2009-server/src/lib.rs rust/crates/rs2009-client/src/lib.rs && CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path rust/Cargo.toml --config profile.test.package.bcrypt.opt-level=3 --config profile.test.package.blowfish.opt-level=3 -p rs2009-db -p rs2009-protocol -p rs2009-server -p rs2009-client tribal_totem -- --nocapture'

No full workspace pass or browser runtime verification is claimed by this
slice. The parent integration runs final workspace checks. No cache, music
or audio assets were fetched.
