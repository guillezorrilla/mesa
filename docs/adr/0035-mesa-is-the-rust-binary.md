# ADR-0035: mesa is the Rust binary, with no Node fallback

Status: proposed (draft for the cutover, rust/CUTOVER.md)
Date: 2026-12-13

## Context

ADR-0034 moved core to Rust one gated unit at a time. The front door, rust/app, now answers most commands itself and hands the rest to the original Node CLI (`node packages/cli/dist/mesa.js` in the runner's checkout, `original.rs`). rust-anything's `app record` runs the original on recorded command lines in a CI home, and `app replay` checks the Rust binary against those recordings. Both need the original to exist. So while the hand-off and the recorder remain, Mesa ships two CLIs and keeps a Node toolchain on every path.

The owner decided (2026-12) that the CLI, and the core it uses, go to Rust. @mesa/core/browser and @mesa/core/phone stay TypeScript, because the app's webview and the phone app import them.

## Decision

- `mesa` is the Rust binary built from rust/app. Mesa.app ships it as Contents/MacOS/mesa, and nothing falls back to Node: `original.rs`, its journal and its kill switches (`RUST_ANYTHING_MODE=old`, `RUST_ANYTHING_UNIT_<NAME>=original`) go. A command the Rust binary does not answer is an error, not a hand-off.
- The recorded app cases become Rust integration tests, rust/app/tests/app_<family>.rs, generated once by rust/app-tests.mjs from rust/app-cases. They run in a fixture home with refusing fakes (tests/common) and are then kept by hand like any other test. `app record` and `app replay` stop, and the cases' expected output changes only through a reviewed edit.
- @mesa/core/browser and @mesa/core/phone stay TypeScript in packages/core, built and tested by `pnpm verify`. packages/cli and the rest of packages/core go once nothing imports them.
- The "lands three times" rule still holds. Core logic and the `mesa` subcommand are written in Rust under rust/, and the app's screen stays in apps/desktop, which still reaches the CLI only through `mesa_command` and the Command server (ADR-0030).

## The cutover

It happens when these are done, each one listed in rust/CUTOVER.md:

1. The sweep list is empty. That covers every hand-off, every `None` and `?` fallback, and every command the front door does not route (attach, feedback, host, init, serve).
2. The app cases pass with `cargo test -- --ignored` in CI, and their `#[ignore]` is removed (`ON = true` in rust/app-tests.mjs).
3. The release builds only the Rust binary. That is "The flip" in rust/CUTOVER.md, with `MESA_RUST_CLI` as the switch until then.

## Consequences

- One binary of a few MB replaces the about 300 MB Node single executable (docs/spikes/decision-assistance-evaluation.md). A start no longer loads core.
- Installed hooks, tmux hooks, the status line and launchd jobs name /Applications/Mesa.app/Contents/MacOS/mesa, so the update swaps the binary under them without a reinstall.
- `mesa about` must attribute the Rust crates the binary links. The Node packages licenses.mjs lists today are no longer in it.
- The recordings stop being refreshed from the original. A behaviour change is now a Rust change plus a test edit, reviewed together.
- Nothing is left to roll back to inside a release. The way back is the previous release, through the updater.

## Evidence

- rust/cutover-inventory.mjs (2026-12-13) found 515 places where rust/app can still reach the original: 17 hand-offs, 7 needs of the original's checkout or words, 258 `None` and 228 `?` fallbacks, and 5 commands it does not route.
- The 1080 recorded app cases, run as Rust tests on a Mac in the fixture home: 1067 pass. Of the 13 that fail, 5 fall back to the original and 8 depend on the host (its tmux version, an installed Obsidian, the checkout's path). rust/CUTOVER.md lists them.
- rust/app cross-builds for aarch64 and x86_64 with `--locked`, lipo joins the two builds, and both slices print the version build.sh checks (0.8.1).
