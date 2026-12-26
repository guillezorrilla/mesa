# Cutover: the Rust `mesa` with no Node fallback

Done 2026-12-14 on rust/final-cutover: main.rs hands nothing to Node (src/unanswered.rs), the app cases run as tests, and the release ships only the Rust binary (ADR-0035, accepted). Finished on rust/final: `mesa phone serve` answers in Rust, the sweeps ported the remaining fallbacks, and packages/cli is gone (step 7 below), so no Node runs anywhere in the CLI. `mesa about`'s licences are build.rs's (the binary's crates and the skills) plus licenses.mjs's (the app's npm packages and Tauri crates). What follows is the plan as written. Since rust/final-handoffs, original.rs and every `crate::original` call are gone and every command in `mesa help` answers in Rust. The sweep list of every fallback and its generator, rust/cutover-inventory.mjs, were removed with the port scaffolding (ADR-0036).

The cutover makes `rust/app`'s binary the only `mesa` (ADR draft: docs/adr/0035-mesa-is-the-rust-binary.md). Paths here are as of the cutover; since ADR-0036 `rust/app` is `rust/mesa-cli` (the binary) over `rust/mesa-core` (the logic). This file holds what it needed that did not wait on the last ports: the exact flip.

## App cases as Rust tests

`node rust/app-tests.mjs && cargo fmt --manifest-path rust/app/Cargo.toml` turns rust/app-cases into rust/app/tests/app_<family>.rs (101 files, one per first word, 1080 cases). Each test calls tests/common's `case(name, argv, exit code)`, which:

- builds the invented home rust/app-fixture.sh builds on the recorder, without the original: the profile as `mesa init --vault` writes it (tests/common/config.yaml is buildConfig's defaults, the vault path filled in per case; `sessions/` and the profile folder 0700), the vault as initVault lays it out (log.md, the template AGENTS.md, index.md, the five folders), the two git projects with the recorder's fixed dates (so the same commit, fc2ad6c9 for lantern-cove), `mesa.yaml` and `registry.yaml` as `register --create` writes them, and the receipts and tasks.json read from app-fixture.sh's own heredocs (one owner while both exist);
- runs the debug binary on the case's argv and stdin in an empty folder, with `env -i` and only HOME, PATH, TMUX_TMPDIR, MESA_TEST_BIN, NO_COLOR, TZ=UTC (the runner's zone), a proxy that refuses, and DEVELOPER_DIR when set;
- compares as `rust-anything app replay` does: the case's folder as [CWD], this home written as the recorder's before rust-anything.json's normalizers run on both sides, `[..]` and `...` wild only in the fields rust-anything.cases.json marks, the exit code, and every file written in the folder against the case's `.out` (paired by normalized name, none extra).

Nothing real is reached: node is off PATH, so a fallback fails the test (`fallback <case>`); PATH is the case's fakes, then /usr/bin:/bin; curl, security, launchctl, open, caffeinate, brew, pbcopy, afplay and say refuse (exit 97); gh answers as an installed, signed-out gh and osascript as an empty Keychain (keychain.rs's get and delete find nothing), and refuse anything else; MESA_TEST_BIN sends the binary's absolute paths (/bin/launchctl, /usr/bin/curl, /usr/bin/osascript, /usr/bin/open) to those fakes, which only a debug build honours, so the generated files are `#![cfg(debug_assertions)]` and compile to nothing under `--release`; tmux runs only through a guard pinned to the case's own TMUX_TMPDIR, and each server a case started is killed by its socket. Tools the recorder lacked (claude, codex, agy, gcloud, twg) stay absent. Not compared: `.effects` (the HTTP CONNECT lines of update check, update revoked and example-008-phone; the network is refused here) and removed-file lists (no case has one).

On since the cutover (2026-12-14): the cases live in rust/app/tests/cases, the fixture's files in tests/common/home, and `cargo test --manifest-path rust/app/Cargo.toml` runs them, in CI too (`pnpm verify native`).

Local run, 2026-12-13, on feat/rust-port at 28e83281 (macOS, debug build, about 70 s): 1067 of 1080 pass.

| Group | Cases | Why |
| --- | --- | --- |
| Falls back: needs the original install | hooks-install-json, automations-install-json | `hooks install` installs the command that runs mesa (`self_words`, `node .../mesa.js`) and hands back when node is not on PATH; `automations install` likewise writes the launchd job's command. At the cutover both write the Rust binary's path (`needs-original` rows). |
| Falls back: not ported | update-check-json, update-revoked-json, example-010-profile | `update check` and `update revoked` read the update host; example-010 is `--profile work automations add` on a profile that does not exist. |
| Host: tmux version | doctor-json, doctor-other-profile-json, example-001-doctor | this machine has tmux 3.7c, the runner 3.8; the recording keeps the version. |
| Host: Obsidian and `open` | obsidian-manager-json, obsidian-manager-text, vault-open-json | Obsidian is installed here (`installed: true`), and `open` is a fake that refuses, where the runner's real `open` failed with LaunchServices' error. |
| Host: repo checkout path | skills-list-json, skills-list-project-json | the bundled skills' `id` and `path` are the recording's checkout (`/Users/runner/work/mesa/mesa/skills/...`); the Rust binary unpacks its own copy to `~/.mesa/.skills` as the release's Node did, so at the cutover the expected files name `[HOME]/.mesa/.skills/...`. |

At the cutover: set `ON = true`, regenerate, and replace rust-app-replay.yml's replay step with `cargo test --manifest-path rust/app/Cargo.toml --tests` (debug) on the same macOS runner with tmux; rust-app-record.yml, rust/app-fixture.sh and rust/app-shard.mjs go, and the heredocs move into tests/common. A new case is then a `.toml` and its expected files written by hand and reviewed, as there is no original to record.

## Shipping

How `mesa` is found and run today:

- Release: release.yml runs `pnpm release:build`, scripts/release/build.sh. build.sh:38-98 builds the CLI as a Node 26 single executable (pinned, checksummed Node, lines 12-15; the esbuild bundle; licenses.mjs's attributions; the version, build number, CHANGELOG.md, the vault template and skills/ as assets), one slice per arch, lipo'd into apps/desktop/src-tauri/binaries/mesa-<triple>. Tauri's `externalBin` (tauri.release.conf.json:6) stages it as Mesa.app/Contents/MacOS/mesa and signs it with Entitlements.plist; build.sh:131-139 runs both slices' `--version`; sign.sh:24-33 checks the hardened runtime and entitlements of the app and of Contents/MacOS/mesa.
- The app: apps/desktop/src-tauri/src/bridge.rs:13-31, `mesa_command`: `MESA_CLI` when set; a release build runs the `mesa` beside its own executable (Contents/MacOS/mesa); a debug build runs `node packages/cli/dist/mesa.js` of the workspace. Every call goes through server.rs:164-175, one long-lived `mesa serve` (the Command server, ADR-0030) started with that same command, else a spawn per call. shell_path.rs puts Contents/MacOS first on PATH, so the sessions the app starts find that `mesa`.
- The CLI install: there is no package or cask (ADR-0017); a terminal reaches the CLI through a link the person makes to Contents/MacOS/mesa, and development uses scripts/dev-link.sh, a ~/.local/bin/mesa shim running node on packages/cli/dist/mesa.js. What hooks, tmux's pane-died hooks, the status line, launchd jobs and the phone run back into is `MesaDeps.self`, the running mesa's own path (/Applications/Mesa.app/Contents/MacOS/mesa for a release), written when they are installed. Node's `mesa` first tries the Command socket (packages/cli/src/mesa.ts, ADR-0032).

The switch, off: `MESA_RUST_CLI` at .github/workflows/release.yml:95 (`'0'`; build.sh refuses anything but 0 or 1). With 1, build.sh:104-114 cross-builds rust/app for both arches with `--locked` and lipo's it into binaries/mesa-rs-<triple>, build.sh:120 adds it to `externalBin` so Tauri stages and signs it as Contents/MacOS/mesa-rs, build.sh:140-147 checks both slices' `--version`, and sign.sh:25-26 checks its runtime and entitlements. The app still runs the Node `mesa`; mesa-rs is there to try the Rust binary on a real install (`MESA_CLI=/Applications/Mesa.app/Contents/MacOS/mesa-rs`, or a terminal), and inside the bundle it has no original (`original::ROOT` is the runner's checkout), so every path the sweep list still names fails with "front door: cannot run the original". Checked here: both targets build with `--locked`, lipo gives `x86_64 arm64`, and both slices print 0.8.1, the version build.sh compares; the release build itself (signing, notarising, Node's download) was not run.

The flip, once the sweep list is empty and `serve` is ported:

1. scripts/release/build.sh: lines 12-15 and 38-98 go (Node, its download, `pnpm --filter @mesa/core --filter @mesa/cli build`, esbuild, the SEA assets, `--build-sea`); lines 104-114 lose the `if` and copy to `$bin-$target` and `$bin-universal-apple-darwin` (binaries/mesa) in place of `$bin-rs-`; line 120 goes, so `externalBin` is tauri.release.conf.json:6's `["binaries/mesa"]`, now the Rust binary; lines 140-147 go, and 131-139 check the Rust `mesa` (keeping the empty-stderr rule). licenses.mjs (line 67) attributes Node's packages: the Rust binary's crates need their own attributions first, since `about licenses` prints them.
2. .github/workflows/release.yml:94-95: the switch goes. setup-node and pnpm stay for the app's webview build.
3. scripts/release/sign.sh:24-27: back to `for binary in "$app" "$app/Contents/MacOS/mesa"; do`.
4. apps/desktop/src-tauri/src/bridge.rs:20-26: the debug branch runs `repo.join("rust/app/target/debug/mesa")` in place of `node packages/cli/dist/mesa.js` (and lines 10-12's comment; the test asserting the script path follows). Lines 16-18 and server.rs:169-170 stay: Contents/MacOS/mesa is now Rust, so `mesa serve` must answer in Rust (it is `unrouted` today).
5. scripts/dev-link.sh:6-11: the shim execs `$PWD/rust/app/target/release/mesa`, with no node.
6. rust/app/src/original.rs goes with the sweep list (`me()`, `current_exe()` alone, already lives in self_path.rs). The files the binary once read from the checkout are embedded already (below).
7. Done on rust/final: packages/cli goes, with mesa.ts's socket fast path (cli-help moves to rust/cli-help, the command table stays as rust/app/commands.json); packages/core keeps what @mesa/core/browser and /phone export; ci.yml and `pnpm verify` stop building the CLI; rust-app-record.yml goes and rust-app-replay.yml runs the app cases (above).
8. Nothing is reinstalled on a released Mac: hooks, tmux hooks, the status line and launchd jobs name /Applications/Mesa.app/Contents/MacOS/mesa, which the update replaces with the Rust binary. A development install whose hooks name `node .../mesa.js` runs `mesa hooks install` again.

## What the binary carries, and what it writes for later

The Rust binary needs no checkout. rust/app/build.rs embeds, and src/assets.rs owns:

- skills/: every file (dotfiles aside) as bytes, unpacked to `~/.mesa/.skills` as bundled-skills.ts unpacks the SEA's (renames only), keyed `<version>+<content hash>` so a development build's edited skills reach it without a version bump (skills.rs `library_dir`);
- CHANGELOG.md (`whats-new`, units/release_notes.rs `notes`);
- the attributions: `cargo metadata` for both Mac targets, normal dependencies from the root, registry crates only (the path crates are Mesa's own), each with its licence files as licenses.mjs reads them, plus every skill with a LICENSE or NOTICE; `{name, version, license, source, text}`, sorted by name and version, the build failing on one with no licence. `mesa about` gives them, and the build number, when build.sh sets `MESA_BUILD` (it does for the Rust slices); a development build answers as Node's does, with none and the note; a release adds licenses.mjs's file of the app's own npm packages and Tauri crates (`MESA_APP_ATTRIBUTIONS`, which build.sh sets).

Every place that writes a command line to run later names `self_path::me()`, this binary's own path with its links resolved (`MesaDeps.self`), never node and mesa.js:

| What | Written by | Through |
| --- | --- | --- |
| tmux's pane-died hook | tmux.rs `ensure_server` (each window opened), board_look.rs (a look that finds it unset); doctor.rs and hooks.rs compare it | `tmux::pane_died_hook`, the one copy (doctor and hooks had their own) |
| the `mesa` shim in sessions' PATH (`<profile>/bin/mesa`) | launch.rs `exec <me> "$@"` | `launch::Ctx.me` |
| a session's host, status line and `decisions prepare` | launch.rs | `Ctx.me` |
| a handoff's delayed `mesa stop` | handoff.rs | `tmux::mesa_command(Ctx.me)` |
| a skill run's `hook ask-guard` | skill_run.rs | `Ctx.me` |
| hooks installed into Claude Code, Codex and Antigravity | hooks.rs (`hooks install`), open_session.rs (Codex's on start) | `hook_file::hook_command` |
| the phone listener's LaunchAgent | phone_pair.rs, launch_agent.rs `program_arguments` | `self_path::me()` |
| the automations scheduler's LaunchAgent | scheduler.rs (`automations install`) | `self_path::me()` |
| attach | attach.rs; the terminal it opens runs tmux's attach argv, which names no mesa | - |
