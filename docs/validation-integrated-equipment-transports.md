# Integrated equipment and Digsite transport checkpoint

On January 1, 2027 the complete locked Rust workspace passed at source commit
1f01861bc9800ccdd0f72313fffe04fe882cc7aa. The repository remained unchanged
throughout the run. The exit code was zero with 1,214 passing tests, zero
failures and 47 optional cases ignored. Formatting and whitespace checks also
passed.

| Target | Passed | Ignored |
| --- | --- | --- |
| Client library | 291 | 26 |
| Native TCP integration | 26 | 0 |
| Configuration | 14 | 0 |
| Database library | 40 | 0 |
| Launcher | 7 | 0 |
| Protocol library | 199 | 7 |
| Native Digsite and Rag anchor contracts | 3 | 3 |
| Server library | 634 | 2 |

The remaining nine ignored cases are opt-in integration and selected-cache
reference targets. All documentation targets passed. The server library
finished in 447.35 seconds and the TCP integration target in 223.18 seconds.
Selected original-cache checks were executed separately in the focused
[Digsite transport batch](validation-digsite-transports.md).

This source contains every completed author implementation inventoried in
[subagent integration status](subagent-integration-status.md), the five
inventory-option layouts, original equipment container positions and opcode
81 removal, and all six original Digsite winch/rope placements. It supersedes
the complete 6006f15 checkpoint for those changes.

The run used two build jobs, the existing shared target directory, disabled
incremental compilation and zero debug information. Both development and test
profiles optimized the existing bcrypt and blowfish dependencies.

    cargo test --manifest-path rust/Cargo.toml --locked \
      --config profile.dev.package.bcrypt.opt-level=3 \
      --config profile.dev.package.blowfish.opt-level=3 \
      --config profile.test.package.bcrypt.opt-level=3 \
      --config profile.test.package.blowfish.opt-level=3 \
      --workspace --no-fail-fast

This regression checkpoint leaves seven broad issues open. Full revision-530
packet coverage, graphical original-map playthrough, personal scenery state
and the remaining regional content still require implementation or validation.
Source-port Java fixtures establish the checked encodings. They do not
constitute captured original-client traffic. Compiler warnings remain.

The earlier checkpoint's seven tests previously labeled database integration
belong to the launcher. Its aggregate 1,200 passing count is unchanged.
