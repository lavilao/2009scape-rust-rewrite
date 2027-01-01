# Complete integrated inventory checkpoint

On January 1, 2027 the complete Rust workspace passed at source commit
6006f158177df499b303f3b8ae204059498fb2a3. The source tree remained unchanged
throughout that run. The exit code was zero with 1,200 passing tests, zero
failures and 45 optional cases ignored.

| Target | Passed | Ignored |
| --- | --- | --- |
| Client library | 290 | 26 |
| Native TCP integration | 26 | 0 |
| Configuration | 14 | 0 |
| Database library | 40 | 0 |
| Launcher | 7 | 0 |
| Protocol library | 195 | 7 |
| Native Digsite and Rag anchor contracts | 2 | 2 |
| Server library | 626 | 2 |

The remaining eight ignored cases are opt-in integration and selected-cache
reference targets. All documentation targets passed. The separately executed
Digsite original-cache checks are documented in
[the original-anchor checkpoint](validation-digsite-map-anchors.md).

This source includes the inventoried completed author work, persistent NPC
impacts, Rag and Bone Man, the corrected original Rag boiler and Digsite
anchors, opcode 27 item recipes and all five inventory-option layouts. It
supersedes the earlier full ff3b42b checkpoint for those integrated changes.

The run used the locked workspace, two build jobs, the shared target directory,
no incremental compilation and zero debug information. Both development and
test profiles optimized the existing bcrypt and blowfish dependencies.

    cargo test --manifest-path rust/Cargo.toml --locked \
      --config profile.dev.package.bcrypt.opt-level=3 \
      --config profile.dev.package.blowfish.opt-level=3 \
      --config profile.test.package.bcrypt.opt-level=3 \
      --config profile.test.package.blowfish.opt-level=3 \
      --workspace --no-fail-fast

This passing run establishes the implemented workspace regression checkpoint.
It does not establish complete revision-530 parity or a graphical original-map
playthrough. Seven broader issues remain open. Subsequent equipment adapter
work requires its own validation and is outside this frozen source commit.

The later [equipment and transport checkpoint](validation-integrated-equipment-transports.md) validates the combined source at 1f01861 with 1,214 passing tests.
