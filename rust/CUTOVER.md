# Cutover: the Rust `mesa` with no Node fallback

Done 2026-12-14 on rust/final-cutover: main.rs hands nothing to Node (src/unanswered.rs), the app cases run as tests, and the release ships only the Rust binary (ADR-0035, accepted). Finished on rust/final: `mesa phone serve` answers in Rust, the sweeps ported the remaining fallbacks, and packages/cli is gone (step 7 below), so no Node runs anywhere in the CLI. `mesa about`'s licences are build.rs's (the binary's crates and the skills) plus licenses.mjs's (the app's npm packages and Tauri crates). What follows is the plan as written. Since rust/final-handoffs, original.rs and every `crate::original` call are gone and every command in `mesa help` answers in Rust, so the sweep list below is historical (its generator, rust/cutover-inventory.mjs, no longer runs against this tree).

The cutover makes `rust/app`'s binary the only `mesa` (ADR draft: docs/adr/0035-mesa-is-the-rust-binary.md). This file holds what it needs that does not wait on the last ports: the sweep list of every fallback left, and the exact flip.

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

## Sweep list

The table at the end is every place the Rust binary still hands a call to the original, by command. Regenerate it after each port wave with `node rust/cutover-inventory.mjs`; the cutover is ready when it has no `hand-off`, `None`, `?` or `unrouted` row left, and every `needs-original` row points at the Rust binary instead. Then `crate::original`, `RUST_ANYTHING_MODE` and `RUST_ANYTHING_UNIT_*` go, with `units/mod.rs`'s fall-through.

How to read it:

- `hand-off` rows are the calls into `crate::original`: one per unit's glue (the answer said None), the stdin hand-backs (`hook`, `piped.rs`, `logs session`, `vault save`), and main.rs for argv clap rejects or a first word no unit takes.
- `None` and `?` rows are where a command gives up. A `?` on a value clap already guarantees (`call.one("session")?` of a required argument) cannot fire, but stays listed: at the cutover each becomes an answer or an `expect` with the reason it cannot be missing.
- `unrouted` rows are whole commands no unit takes yet: none today.
- `needs-original` rows answer in Rust but read where the Node install is. None is left: `self_path::me()` is `current_exe()` alone, and skills/, CHANGELOG.md and the attributions are embedded (below). Installed hooks that name `node .../mesa.js` read as Mesa's own but stale (`isMesaHook` ignores the path), so doctor and `hooks status` say `needs an update: run mesa hooks install`.

The read is static (Node builtins, nothing run): a function's None counts only when its return type carries an `ExitCode` (or is the prelude's `Option<Step>`), and a command is labelled by the match arm that enters a file, else every command whose modules reach it. A closure's `?` inside such a function is listed too, so a few `?` rows are not fallbacks.

<!-- inventory:start -->

Generated by `node rust/cutover-inventory.mjs` (275 ?, 235 None, 17 hand-off). Paths are under rust/app/src. `hand-off` runs the original; `needs-original` answers in Rust but reads where the original is installed (its mesa.js, node, the repo root), which the cutover must repoint at the Rust binary; `None` and `?` give up inside a function whose None becomes a fallback (one `?` row per function, its lines listed); `unrouted` is a first word no unit takes. Command is the arm that enters the file, else every command that reaches it, else `shared (N commands)`.

| Command | File:line | Kind | Reason |
| --- | --- | --- | --- |
| about licenses | units/release_notes.rs:54 | ? | answer: ? on a missing value (1 site) |
| about, about licenses, whats-new | units/release_notes.rs:114,125,135,136 | ? | whats_new: ? on a missing value (4 sites) |
| agents | agents.rs:17,22,29 | ? | answer: ? on a missing value (3 sites) |
| answer | answer.rs:127,128,137,138,145,150 | ? | structured: ? on a missing value (6 sites) |
| answer | answer.rs:160,182,183,195,240,242,244,258,259 | ? | answer: ? on a missing value (9 sites) |
| answer | answer.rs:220 | None | answer: None |
| answer | answer.rs:238 | None | answer: (None, None) => return None, |
| archive | units/profile_paths.rs:127 | ? | answer: ? on a missing value (1 site) |
| attach | attach.rs:27,31,33,34,37,41,43,44,46,63,77,78,80 | ? | answer: ? on a missing value (13 sites) |
| automations approve, automations cancel, automations remove, automations enable, automations disable, queue remove | locked.rs:15,18,21 | ? | no_folder: ? on a missing value (3 sites) |
| automations approve, automations cancel, automations remove, automations enable, automations disable, queue remove | locked.rs:30,32,35,37,49,52,53,55,61,64,65,70,71 | ? | answer: ? on a missing value (13 sites) |
| automations approve, automations cancel, automations remove, automations enable, automations disable, queue remove | locked.rs:39 | None | answer: return None; |
| automations approve, automations cancel, automations remove, automations enable, automations disable, queue remove | locked.rs:56 | None | answer: return None; |
| automations approve, automations cancel, automations remove, automations enable, automations disable, queue remove | locked.rs:77 | None | answer: _ => None, |
| automations list, automations tick, browser external, dependency, decisions context and 31 more | fresh.rs:16,21,25,27,35,36,40,47,50,54,60 | ? | answer: ? on a missing value (11 sites) |
| automations list, automations tick, browser external, dependency, decisions context and 31 more | fresh.rs:29 | None | answer: return None; |
| automations list, automations tick, browser external, dependency, decisions context and 31 more | fresh.rs:44 | None | answer: _ => return None, |
| automations list, automations tick, browser external, dependency, decisions context and 31 more | fresh.rs:65 | None | answer: Err(("not_found", _)) => None, |
| automations list, automations tick, browser external, dependency, decisions context and 31 more | fresh.rs:81 | None | answer: _ => return None, |
| automations status, automations install, automations uninstall | scheduler.rs:157,158,160,168,171,176,177,179,182,196,198,209,214,222,227,234,275,279,282,285,293,294,295 | ? | answer: ? on a missing value (23 sites) |
| backup create | backup.rs:19,24,28,29,39,44,46,62,64,66,68 | ? | create: ? on a missing value (11 sites) |
| backup create | backup.rs:56 | None | create: return None; |
| check | units/profile_paths.rs:299,300 | ? | answer: ? on a missing value (2 sites) |
| config | units/profile_paths.rs:33 | ? | answer: ? on a missing value (1 site) |
| config | units/profile_paths.rs:36 | None | answer: Ok(_) => None, |
| config set | config_set.rs:22,23,24,28 | ? | answer: ? on a missing value (4 sites) |
| config set | config_set.rs:52 | ? | set: ? on a missing value (1 site) |
| config set | config_set.rs:69,79,93 | ? | set_path: ? on a missing value (3 sites) |
| config set | config_set.rs:87 | None | set_path: return None; |
| config set | config_set.rs:111,128,129 | ? | write: ? on a missing value (3 sites) |
| config, projects, fork, wake, swap, handoff | config.rs:731,733 | ? | open: ? on a missing value (2 sites) |
| decisions key set | key_set.rs:36,43,45,55,84,88,95,96,99,102,105,111,115,125,131 | ? | answer: ? on a missing value (15 sites) |
| decisions log | decision_log.rs:206,218,224,229,262 | ? | answer: ? on a missing value (5 sites) |
| decisions mcp | decision_mcp.rs:85 | ? | answer_call: ? on a missing value (1 site) |
| decisions place | decision_place.rs:383,386,387,388,389,391,398,416,425,430,433,440,444 | ? | answer: ? on a missing value (13 sites) |
| decisions place | decision_place.rs:434 | None | answer: Ok(Some(_)) => None, |
| decisions status | decision_status.rs:145,149,150,151,152,183,188 | ? | answer: ? on a missing value (7 sites) |
| discover | discover.rs:43,51,58,61,62 | ? | answer: ? on a missing value (5 sites) |
| doctor, doctor install | doctor.rs:50,63 | ? | install: ? on a missing value (2 sites) |
| doctor, doctor install | doctor.rs:81,83,87,94 | ? | answer: ? on a missing value (4 sites) |
| doctor, doctor install | doctor.rs:85 | None | answer: None |
| files link, image preview, image send, review changes, review notes, review notes clear, review notes edit, review notes remove, review notes resolve, review notes send, review responses, sessions config, sessions controls, sessions mode, sessions model, browser annotate-preview, browser annotate-send, browser select | units/profile_paths.rs:219 | ? | answer: ? on a missing value (1 site) |
| files read, files open, files tree, files search, files write and 3 more | files.rs:25 | None | answer: return None; |
| files read, files open, files tree, files search, files write and 3 more | files.rs:30,34,38,39,41,50,53,60,64,65,70,94,95,103,104,112,133,137,146,149,154,158 | ? | answer: ? on a missing value (22 sites) |
| files read, files open, files tree, files search, files write and 3 more | files.rs:162 | None | answer: Ok(_) => None, |
| files read, files open, files tree, files search, files write and 3 more | files.rs:165 | None | answer: _ => None, |
| files read, files open, files tree, files search, files write and 3 more | files.rs:168 | None | answer: _ => None, |
| files read, files open, files tree, files search, files write and 3 more | files.rs:179 | None | line_flag: return None; |
| files read, files open, files tree, files search, files write and 3 more | files.rs:187 | None | line_flag: None => None, |
| force-start | force_start.rs:22,26,27,31,35,37,42,43,44,80 | ? | answer: ? on a missing value (10 sites) |
| force-start | force_start.rs:39 | None | answer: return None; |
| fork | fork.rs:19,25,26,28,54,58,85,89,91,107,154,163,171,174,192,203 | ? | answer: ? on a missing value (16 sites) |
| fork | fork.rs:77 | None | answer: return None; |
| fork | fork.rs:87 | None | answer: None |
| fork | fork.rs:112 | None | answer: None => None, |
| fork | fork.rs:164 | None | answer: None => None, |
| fork | fork.rs:197 | None | answer: None, |
| fork | fork.rs:199 | None | answer: None, |
| fork | units/profile_paths.rs:226 | ? | answer: ? on a missing value (1 site) |
| gates | units/format.rs:41 | ? | answer: ? on a missing value (1 site) |
| gates advise | units/format.rs:53,54 | ? | answer: ? on a missing value (2 sites) |
| gates advise | units/format.rs:55 | None | answer: return None; |
| gates create | checks.rs:43,54,61,68,76,83,90,96,99,103,110,127,134,141,149,159,162,164,166,181,185,190,193,218,222 | ? | refuse: ? on a missing value (25 sites) |
| gates create | checks.rs:45 | None | refuse: return None; |
| gates create | checks.rs:52 | None | refuse: return None; |
| gates create | checks.rs:56 | None | refuse: return None; |
| gates create | checks.rs:63 | None | refuse: return None; |
| gates create | checks.rs:70 | None | refuse: return None; |
| gates create | checks.rs:78 | None | refuse: return None; |
| gates create | checks.rs:85 | None | refuse: return None; |
| gates create | checks.rs:105 | None | refuse: return None; |
| gates create | checks.rs:112 | None | refuse: return None; |
| gates create | checks.rs:129 | None | refuse: return None; |
| gates create | checks.rs:136 | None | refuse: return None; |
| gates create | checks.rs:143 | None | refuse: return None; |
| gates create | checks.rs:156 | None | refuse: return None; |
| gates create | checks.rs:183 | None | A pull request's URL (URL.canParse) is pr_merge.rs's to read. |
| gates create | checks.rs:211 | None | refuse: return None; |
| gates create | checks.rs:224 | None | refuse: return None; |
| gates create | checks.rs:228 | None | refuse: _ => return None, |
| gates create, tasks create | task_create.rs:21,37,49,83,86 | ? | task: ? on a missing value (5 sites) |
| gates create, tasks create | task_create.rs:34 | None | task: return None; |
| gates create, tasks create | task_create.rs:38 | None | task: return None; |
| gates create, tasks create | task_create.rs:96,97,98,102,121 | ? | gate: ? on a missing value (5 sites) |
| gates create, tasks create | task_create.rs:100 | None | gate: return None; |
| guardrail check | guardrail.rs:152 | ? | answer: ? on a missing value (1 site) |
| handoff | handoff.rs:30,37,41,42,44,45,48,54,81,117,126,127,132,136,138,146,150,176,202,206,207,221,226,227,230,241,242,281 | ? | answer: ? on a missing value (28 sites) |
| handoff | handoff.rs:71 | None | answer: None |
| handoff | handoff.rs:74 | None | answer: return None; |
| handoff | handoff.rs:114 | None | answer: return None; |
| handoff | handoff.rs:148 | None | answer: None |
| handoff | handoff.rs:252 | None | answer: None => return None, |
| handoff | handoff.rs:277 | None | answer: None, |
| handoff | units/profile_paths.rs:238 | ? | answer: ? on a missing value (1 site) |
| help | help.rs:19,21,23 | ? | answer: ? on a missing value (3 sites) |
| history, history search | native_history.rs:35,39,48,60 | ? | history: ? on a missing value (4 sites) |
| history, history search | native_history.rs:91,103,107,108 | ? | search: ? on a missing value (4 sites) |
| history, history search | native_history.rs:155,156,159,160,161,163,164,173,179,180,181 | ? | listed: ? on a missing value (11 sites) |
| history, history search | native_history.rs:166 | None | listed: return None; |
| hook, hook tmux, hook ask-guard | hook.rs:28 | hand-off | runs the original: return crate::pane_died::answer(call).unwrap_or_else(\|\| crate::original::run(argv)); |
| hook, hook tmux, hook ask-guard | hook.rs:31 | hand-off | runs the original: return crate::original::run(argv); |
| hook, hook tmux, hook ask-guard | hook.rs:39 | hand-off | runs the original: answered.unwrap_or_else(\|\| crate::original::run_with_stdin(argv, &input)) |
| hook, hook tmux, hook ask-guard | hook.rs:55,71,80,83,94,111,113,125,140,144,146,156,188,190,195,202,206 | ? | agent_hook: ? on a missing value (17 sites) |
| hook, hook tmux, hook ask-guard | hook.rs:85 | None | agent_hook: Err(()) => return None, |
| hook, hook tmux, hook ask-guard | hook.rs:96 | None | agent_hook: return None; |
| hooks status, hooks install, hooks uninstall | hooks.rs:44,46,48 | ? | answer: ? on a missing value (3 sites) |
| hooks status, hooks install, hooks uninstall | hooks.rs:57 | None | answer: _ => None, |
| hooks status, hooks install, hooks uninstall | hooks.rs:89,90,92,113 | ? | status: ? on a missing value (4 sites) |
| hooks status, hooks install, hooks uninstall | hooks.rs:201,204,207,208,209,213,214,215,218,222 | ? | change: ? on a missing value (10 sites) |
| host | host_session.rs:97,98,105,106,124,139,150,153 | ? | host: ? on a missing value (8 sites) |
| host | host_session.rs:157 | None | host: None |
| impact | impact.rs:358,370,374,380,382,387,393,395,397,400,414,416,427,443,477,478,487,542,550 | ? | report: ? on a missing value (19 sites) |
| impact | impact.rs:384 | None | report: return None; |
| impact | impact.rs:544 | None | report: None => return None, |
| impact mark | impact_mark.rs:17,18,24,32,33,36,40,42,46,51 | ? | answer: ? on a missing value (10 sites) |
| impact mark | impact_mark.rs:47 | None | answer: None => None, |
| import list, import status, import goal | imports.rs:22,38,39,62 | ? | answer: ? on a missing value (4 sites) |
| import list, import status, import goal | imports.rs:81 | None | answer: _ => None, |
| import list, import status, import goal | imports.rs:104,107,111 | ? | listed: ? on a missing value (3 sites) |
| import list, import status, import goal | imports.rs:131,139,140,141 | ? | find: ? on a missing value (4 sites) |
| import list, import status, import goal | imports.rs:176,184,192,198 | ? | ticket_prompt: ? on a missing value (4 sites) |
| import list, import status, import goal | imports.rs:183 | None | ticket_prompt: Some(None) => None, |
| import list, import status, import goal | imports.rs:199 | None | ticket_prompt: None => None, |
| import list, import status, import goal | imports.rs:226,242 | ? | goal_for: ? on a missing value (2 sites) |
| import list, import status, import goal | imports.rs:231 | None | goal_for: None |
| import list, import status, import goal | imports.rs:267,268,270,293 | ? | open_goal: ? on a missing value (4 sites) |
| import list, import status, import goal | imports.rs:282 | None | open_goal: return None; |
| import refresh | import_refresh.rs:21,25,26,32,61,63,65,72 | ? | answer: ? on a missing value (8 sites) |
| import refresh | import_refresh.rs:56 | None | answer: return None; |
| import refresh | import_refresh.rs:94,95,102,103,109,115,123,128,132,173 | ? | run: ? on a missing value (10 sites) |
| init, profile create | profile_init.rs:68,69,70,71,72,76,80 | ? | init: ? on a missing value (7 sites) |
| init, profile create | profile_init.rs:92,93,95,100,101,114,123,124,133 | ? | profile_create: ? on a missing value (9 sites) |
| init, profile create | profile_init.rs:131 | None | profile_create: None |
| installs | installs.rs:44,73,75,77,89 | ? | answer: ? on a missing value (5 sites) |
| instructions list | instructions.rs:19 | None | answer: None => None, |
| instructions list | instructions.rs:21,24,25,26,27,30,31 | ? | answer: ? on a missing value (7 sites) |
| interrupt | units/profile_paths.rs:122 | ? | answer: ? on a missing value (1 site) |
| keys | units/profile_paths.rs:261 | ? | answer: ? on a missing value (1 site) |
| keys | units/profile_paths.rs:275 | None | answer: return None; |
| log, daily | daily.rs:27,31,35,41,42,47,55,60,61 | ? | log: ? on a missing value (9 sites) |
| log, daily | daily.rs:73,80,85,90,94,95 | ? | daily: ? on a missing value (6 sites) |
| log, daily | daily.rs:114,118 | ? | vault: ? on a missing value (2 sites) |
| log, daily | daily.rs:139 | None | require_log: _ => None, |
| log, daily | daily.rs:167,178,182,189 | ? | prepare: ? on a missing value (4 sites) |
| log, daily | daily.rs:174 | None | prepare: return None; |
| log, daily | daily.rs:177 | None | prepare: Err(_) if !file.exists() => None, |
| log, daily | daily.rs:179 | None | prepare: _ => return None, |
| log, daily | daily.rs:245 | ? | preflight: ? on a missing value (1 site) |
| logs ask | logs_ask.rs:72,86,113,118 | ? | from_words: ? on a missing value (4 sites) |
| logs ask | logs_ask.rs:155,169,173,176,180,196,198,203,209,243,245,253,281,287,334 | ? | ask: ? on a missing value (15 sites) |
| logs ask | logs_ask.rs:240 | None | ask: None => None, |
| logs asks, logs asking | logs_asks.rs:17,42,46,49,58,64 | ? | answer: ? on a missing value (6 sites) |
| logs asks, logs asking | logs_asks.rs:51 | None | answer: Err(_) => return None, |
| logs asks, logs asking | logs_asks.rs:60 | None | answer: Err(_) => return None, |
| logs asks, logs asking | logs_asks.rs:73 | None | answer: _ => None, |
| logs asks, logs asking | logs_asks.rs:80 | None | token_refusal: return None; |
| logs counts | logs_metrics.rs:26,29,33,45 | ? | answer: ? on a missing value (4 sites) |
| logs deploys | logs_deploys.rs:31,40,41,45,48,49,54,59 | ? | answer: ? on a missing value (8 sites) |
| logs errors samples, logs errors | logs_errors.rs:37,38,42,52,53,62,67,89,93,94 | ? | samples: ? on a missing value (10 sites) |
| logs errors samples, logs errors | logs_errors.rs:73 | None | samples: Some(_) => return None, |
| logs errors samples, logs errors | logs_errors.rs:113,121,124,129,136,145,148,151,156,158,161,163,165,166 | ? | errors: ? on a missing value (14 sites) |
| logs gcp, logs query | logs_gcp.rs:24,32,35,38,41,45,59,64,65,66 | ? | answer: ? on a missing value (10 sites) |
| logs gcp, logs query | logs_gcp.rs:98 | ? | agent_gate: ? on a missing value (1 site) |
| logs gcp, logs query | logs_gcp.rs:113 | ? | query: ? on a missing value (1 site) |
| logs gcp, logs query | logs_gcp.rs:128,136,144,154,157,169 | ? | services: ? on a missing value (6 sites) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:32,33,43 | ? | answer: ? on a missing value (3 sites) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:55 | None | answer: _ => None, |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:61 | ? | person_only: ? on a missing value (1 site) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:69 | ? | gcp_config: ? on a missing value (1 site) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:89,94 | ? | configured: ? on a missing value (2 sites) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:110 | ? | login: ? on a missing value (1 site) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:147,178,183,191 | ? | setup: ? on a missing value (4 sites) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:238,248,256,257,264,275,277,280,299 | ? | projects: ? on a missing value (9 sites) |
| logs projects, logs envs, logs setup, logs login, logs enable | logs_cloud.rs:403,418,419,425,439,443,444 | ? | envs: ? on a missing value (7 sites) |
| logs session | logs_session.rs:27 | None | answer: Some(_) => None, |
| logs session | logs_session.rs:29,41,49,57,62,64,65,77,81,85,92,103,140 | ? | answer: ? on a missing value (13 sites) |
| logs session | logs_session.rs:37 | hand-off | runs the original: _ => return Some(crate::original::run_with_stdin(&args(), &input)), |
| logs sources, logs files, logs modules, logs file, logs run and 2 more | logs_local.rs:27,36,49,51,55,64,68,72,80,100,105,115 | ? | answer: ? on a missing value (12 sites) |
| logs sources, logs files, logs modules, logs file, logs run and 2 more | logs_local.rs:135 | None | answer: _ => None, |
| logs sources, logs files, logs modules, logs file, logs run and 2 more | logs_local.rs:169,177,180 | ? | file: ? on a missing value (3 sites) |
| logs sources, logs files, logs modules, logs file, logs run and 2 more | logs_local.rs:394,397,398,401,403,410,412,435,438,439,459 | ? | sources: ? on a missing value (11 sites) |
| logs star | logs_star.rs:13,17,21,34 | ? | answer: ? on a missing value (4 sites) |
| logs star | logs_star.rs:15 | None | answer: return None; |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:20,22,30,35,36,38,41,51,52,69 | ? | answer: ? on a missing value (10 sites) |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:26 | None | answer: Err(_) => return None, |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:55 | None | answer: Err(("", _, _)) => return None, |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:76 | None | answer: _ => None, |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:82,88,94 | ? | save: ? on a missing value (3 sites) |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:107,108,112,114,117,118,119 | ? | export: ? on a missing value (7 sites) |
| logs views export, logs views import, logs views import-metrics | logs_views.rs:115 | None | export: return None; |
| logs volume | logs_volume.rs:23,33,34,38,44,48,49,50,54 | ? | answer: ? on a missing value (9 sites) |
| logs, logs request | logs_read.rs:30,32,43 | ? | answer: ? on a missing value (3 sites) |
| logs, logs request | logs_read.rs:61 | None | answer: _ => None, |
| logs, logs request | logs_read.rs:310,311,315,336,361 | ? | request: ? on a missing value (5 sites) |
| logs, logs request | logs_read.rs:353 | None | request: Err(Failed::Printed(_)) => return None, |
| logs, logs request | logs_read.rs:362 | None | request: None => None, |
| map | map.rs:22,26,42,43,47,51,56,62,63,72 | ? | answer: ? on a missing value (10 sites) |
| map | map.rs:40 | None | answer: return None; |
| map | map.rs:69 | None | answer: Err(_) => return None, |
| merge | merge.rs:124,138,142,158,161,164,165,171,174 | ? | merge: ? on a missing value (9 sites) |
| merge | merge.rs:186,187,189,191,192,193,194 | ? | answer: ? on a missing value (7 sites) |
| merge | units/profile_paths.rs:223 | ? | answer: ? on a missing value (1 site) |
| notifications, notifications read, notifications clear, notifications delivery, notifications deliver, notifications delivered | inbox.rs:824,831,836 | ? | answer: ? on a missing value (3 sites) |
| notifications, notifications read, notifications clear, notifications delivery, notifications deliver, notifications delivered | inbox.rs:834 | None | answer: _ => return None, |
| obsidian vaults, vault open, obsidian manager | obsidian.rs:12,14 | ? | answer: ? on a missing value (2 sites) |
| obsidian vaults, vault open, obsidian manager | obsidian.rs:83 | None | open_uri: return None; |
| obsidian vaults, vault open, obsidian manager | obsidian.rs:85 | ? | open_uri: ? on a missing value (1 site) |
| obsidian vaults, vault open, obsidian manager | obsidian.rs:113,117,124,135,138,148,150,151,199 | ? | open: ? on a missing value (9 sites) |
| open, worker | start.rs:42 | None | answer: None |
| open, worker | start.rs:50,64,65,66,184,192,193,202,203,211,212,247 | ? | answer: ? on a missing value (12 sites) |
| open, worker | start.rs:71 | None | answer: None |
| open, worker | start.rs:156 | None | answer: None |
| open, worker | start.rs:177 | None | answer: None |
| open, worker | start.rs:217 | None | answer: _ => None, |
| open, worker | task_start.rs:33,34 | ? | ready: ? on a missing value (2 sites) |
| open, worker | task_start.rs:74,92,105,118 | ? | start: ? on a missing value (4 sites) |
| open, worker | task_start.rs:88 | None | start: return None; |
| panel, prompt | units/profile_paths.rs:119 | ? | answer: ? on a missing value (1 site) |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:26 | None | answer: _ => None, |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:46,51,54,56,58,69,71 | ? | logs: ? on a missing value (7 sites) |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:48 | None | logs: return None; |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:52 | None | logs: None => None, |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:141 | None | archive: return None; |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:143,144,147,158,159 | ? | archive: ? on a missing value (5 sites) |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:166,167,170,171,177,182,186 | ? | unarchive: ? on a missing value (7 sites) |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:174 | None | unarchive: None |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:218,219,226 | ? | interrupt: ? on a missing value (3 sites) |
| panel, prompt, interrupt, unarchive, archive and 5 more | session_ops.rs:262,266,270,273 | ? | awake: ? on a missing value (4 sites) |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:15,22,25,38,46,50,54,57,62,65,70,72,73,90,93,99,105,117,121,126,130,157,163,166,178,181,184,185 | ? | answer: ? on a missing value (28 sites) |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:23 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:32 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:55 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:63 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:77 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:91 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:101 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:124 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:136 | None | answer: _ => return None, |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:161 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:168 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:175 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:187 | None | answer: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:192 | None | answer: _ => None, |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:200 | ? | session: ? on a missing value (1 site) |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:203 | None | session: return None; |
| panel, prompt, show, goal, diff and 48 more | lookups.rs:238 | ? | whole_flag: ? on a missing value (1 site) |
| phone beta | phone_beta.rs:13 | ? | answer: ? on a missing value (1 site) |
| phone pair, phone serve | phone_pair.rs:232,233,237,238,246,251,252,253,255,258,259,261,291,299,301,312,322 | ? | start: ? on a missing value (17 sites) |
| phone pair, phone serve | phone_pair.rs:334,335,338 | ? | serve: ? on a missing value (3 sites) |
| phone pair, phone serve | phone_pair.rs:340 | None | serve: Ok(Some(kept)) if kept.get("phoneKey").is_some_and(crate::js_json::truthy) => None, |
| phone pair, phone serve | phone_pair.rs:352,353,354,358,361,376,377,382,390,401,403,412,413,414,421,426 | ? | status: ? on a missing value (16 sites) |
| phone pair, phone serve | phone_pair.rs:436,437,438,443,445,449,462 | ? | unpair: ? on a missing value (7 sites) |
| phone pair, phone serve | phone_pair.rs:444 | None | unpair: None, |
| phone push-test, phone push | phone_push.rs:39,43,50,57,59,93 | ? | test: ? on a missing value (6 sites) |
| phone push-test, phone push | phone_push.rs:49 | None | test: None, |
| phone push-test, phone push | phone_push.rs:77 | None | test: return None; |
| phone push-test, phone push | phone_push.rs:258,263,264,265 | ? | push: ? on a missing value (4 sites) |
| pr-events | pr_event_delivery.rs:19,29,30,32,40,46,50,61,70,84,86,88,94,102,103,104,107 | ? | answer: ? on a missing value (17 sites) |
| pr-events | pr_event_delivery.rs:38 | None | answer: return None; |
| pr-events | pr_events.rs:45,46,47,53,57,58,59,60,61,64 | ? | answer: ? on a missing value (10 sites) |
| profile | units/profile_paths.rs:294,295 | ? | answer: ? on a missing value (2 sites) |
| profile list, profile use, profile open, profile remove, profile rename | profiles.rs:15,17,21,26,27,29,33,37,40,42,47,53 | ? | answer: ? on a missing value (12 sites) |
| profile list, profile use, profile open, profile remove, profile rename | profiles.rs:112,117,118 | ? | existing: ? on a missing value (3 sites) |
| profile list, profile use, profile open, profile remove, profile rename | profiles.rs:137,138,144,161,165,168,172,185,191,195,197,198,201,207,210,217,219 | ? | admin: ? on a missing value (17 sites) |
| profile list, profile use, profile open, profile remove, profile rename | profiles.rs:231 | None | admin: _ => None, |
| profile list, profile use, profile open, profile remove, profile rename | profiles.rs:326,327,328,333,338,339,343,347,349,350,351,352,361,365,368,369,370,372,373,374,380,383,386,391,393 | ? | rename: ? on a missing value (25 sites) |
| projects | units/profile_paths.rs:40,51,52,54,75 | ? | answer: ? on a missing value (5 sites) |
| projects | units/profile_paths.rs:77 | None | answer: return None; |
| projects clone | project_clone.rs:95,105,108,109,116,132,141 | ? | answer: ? on a missing value (7 sites) |
| projects clone | project_clone.rs:103 | None | answer: return None; |
| projects clone | project_clone.rs:125 | None | answer: Err(_) => return None, |
| projects clone | project_clone.rs:153,170,173,176,181,187,192,196 | ? | clone_and_register: ? on a missing value (8 sites) |
| projects clone | project_clone.rs:155 | None | clone_and_register: crate::process::Outcome::Done(_) => None, |
| projects set | projects_set.rs:34,35,37,38,41,42,49,63,67,71 | ? | answer: ? on a missing value (10 sites) |
| projects set | projects_set.rs:60 | None | answer: return None; |
| projects set | projects_set.rs:64 | None | answer: None => None, |
| projects trust | project_trust.rs:142,149,157,160,161,162,163,170,173,203,209,216,241,245,251,261,274 | ? | answer: ? on a missing value (17 sites) |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:16,17,30,41,43,46,50,61,69,72,77,83,92,99,104 | ? | answer: ? on a missing value (15 sites) |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:27 | None | answer: None |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:56 | None | answer: return None; |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:64 | None | answer: _ => return None, |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:85 | None | answer: return None; |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:93 | None | answer: return None; |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:106 | None | answer: return None; |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:111 | None | answer: _ => None, |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:152 | ? | not_a_folder: ? on a missing value (1 site) |
| projects update, adopt, grid save, grid remove, projects discover, worktrees rerun | opened.rs:154 | None | not_a_folder: return None; |
| projects, unregister, check | projects.rs:342 | ? | opened: ? on a missing value (1 site) |
| projects, unregister, check | projects.rs:350,351 | ? | registered: ? on a missing value (2 sites) |
| projects, unregister, check | projects.rs:365,366,372 | ? | no_check: ? on a missing value (3 sites) |
| projects, unregister, check | projects.rs:386,392,394 | ? | logs_entry: ? on a missing value (3 sites) |
| prompts save, prompts remove | prompts.rs:19,20,25,28,48,55,58,59,74,75 | ? | answer: ? on a missing value (10 sites) |
| prompts save, prompts remove | prompts.rs:82 | None | answer: _ => None, |
| prompts save, prompts remove | prompts.rs:107 | None | invalid: _ => None, |
| prompts save, prompts remove | prompts.rs:116 | ? | invalid: ? on a missing value (1 site) |
| prs merge | pr_merge.rs:34 | None | answer: None |
| prs merge | pr_merge.rs:36,38,40,47,81,88,93,101,116,164,165,166 | ? | answer: ? on a missing value (12 sites) |
| prs merge | pr_merge.rs:53 | None | answer: None if url => None, |
| prs merge | pr_merge.rs:73 | None | answer: None => None, |
| prs merge | pr_merge.rs:123 | None | answer: None |
| prs merge | pr_merge.rs:142 | None | answer: Some("off") => None, |
| prs merge | pr_merge.rs:145 | None | answer: _ => None, |
| prs merge | pr_merge.rs:177 | None | answer: Some(ran) if ran.ok => None, |
| prs merge | pr_merge.rs:292 | ? | reach: ? on a missing value (1 site) |
| prs merge | pr_merge.rs:324,335 | ? | url_target: ? on a missing value (2 sites) |
| prs, prs setup | prs.rs:147,151,152,154,163,167,169 | ? | projects: ? on a missing value (7 sites) |
| prs, prs setup | prs.rs:170 | None | projects: Err(()) => None, |
| prs, prs setup | prs.rs:178,191 | ? | setup: ? on a missing value (2 sites) |
| prs, prs setup | prs.rs:187 | None | setup: None => None, |
| prs, prs setup | prs.rs:226,240,242,248,250,269,284 | ? | list: ? on a missing value (7 sites) |
| read, unread | units/profile_paths.rs:132 | ? | answer: ? on a missing value (1 site) |
| read, unread | units/profile_paths.rs:139 | None | answer: return None; |
| receipts, receipts show | receipt_list.rs:21 | None | answer: return None; |
| receipts, receipts show | receipt_list.rs:23,27,28,30,41,50,62 | ? | answer: ? on a missing value (7 sites) |
| receipts, receipts show | receipt_list.rs:39 | None | answer: return None; |
| reports | child_reports.rs:17,26,27,28,29,32,35 | ? | deliver: ? on a missing value (7 sites) |
| reports | child_reports.rs:33 | None | deliver: return None; |
| reports | child_reports.rs:41 | None | deliver: return None; |
| reports | child_reports.rs:76,82,91,95,96,98,99,100,101,103,118,125 | ? | answer: ? on a missing value (12 sites) |
| reports | child_reports.rs:88 | None | answer: Err(()) => return None, |
| rewind | rewind.rs:16,21,22,24,25,29,34,42,49,63,66,79 | ? | rewind: ? on a missing value (12 sites) |
| rewind | rewind.rs:65 | None | rewind: None => None, |
| rm, stop | remove.rs:419,420,423 | ? | answer: ? on a missing value (3 sites) |
| rm, stop | remove.rs:425 | None | answer: return None; |
| rm, stop | remove.rs:436,437,438 | ? | descendants: ? on a missing value (3 sites) |
| rm, stop | stop.rs:146,147,149,151,153,155 | ? | stop: ? on a missing value (6 sites) |
| rm, stop | stop.rs:180 | ? | stop_first: ? on a missing value (1 site) |
| rm, stop | stop.rs:191,192,194,204,212,216 | ? | descendants: ? on a missing value (6 sites) |
| rm, stop | stop.rs:263,266,283,287,293,295,313,317 | ? | sleep: ? on a missing value (8 sites) |
| rm, stop | stop.rs:297 | None | sleep: return None; |
| rm, stop | stop.rs:315 | None | sleep: return None; |
| rm, stop | units/profile_paths.rs:247,249 | ? | answer: ? on a missing value (2 sites) |
| run | skill_run.rs:33,38,46,57,58,62 | ? | answer: ? on a missing value (6 sites) |
| run | skill_run.rs:93,94,100,103,104 | ? | run_text: ? on a missing value (5 sites) |
| run | skill_run.rs:142,154,172,182,183,192,199,208,212,233,237,240,270,273,274,291,297,302,304,326,328,329,350,361,363,367,372 | ? | start: ? on a missing value (27 sites) |
| run | skill_run.rs:144 | None | start: None => None, |
| run | skill_run.rs:170 | None | start: None |
| run | skill_run.rs:211 | None | start: None => None, |
| run | skill_run.rs:235 | None | start: None |
| run | skill_run.rs:271 | None | start: None => None, |
| run | skill_run.rs:813,815,819 | ? | refused: ? on a missing value (3 sites) |
| search | search.rs:20,24,25,29,32,35,40 | ? | answer: ? on a missing value (7 sites) |
| send | send.rs:65,70 | ? | answer: ? on a missing value (2 sites) |
| send | units/profile_paths.rs:258 | ? | answer: ? on a missing value (1 site) |
| serve | serve.rs:19,20 | ? | answer: ? on a missing value (2 sites) |
| serve | serve.rs:34 | None | answer: None |
| sessions | units/profile_paths.rs:151 | None | answer: return None; |
| sessions | units/profile_paths.rs:170,178 | ? | answer: ? on a missing value (2 sites) |
| show, goal, diff | units/profile_paths.rs:121 | ? | answer: ? on a missing value (1 site) |
| sidebar tabs | sidebar.rs:33 | None | answer: return None; |
| sidebar tabs | sidebar.rs:35,39,40 | ? | answer: ? on a missing value (3 sites) |
| skills list, skills sync | skills.rs:27 | None | answer: _ => None, |
| skills list, skills sync | skills.rs:132,140,145,146,154,167,172 | ? | scope: ? on a missing value (7 sites) |
| skills list, skills sync | skills.rs:147 | None | scope: return None; |
| skills list, skills sync | skills.rs:278,279,280,284,285,292 | ? | sync: ? on a missing value (6 sites) |
| skills list, skills sync | skills.rs:585,586,588,592,593,594,595,596,606,618,626,636,637,663,700,735,744,747,756 | ? | list: ? on a missing value (19 sites) |
| skills list, skills sync | skills.rs:599 | None | list: Some(Value::Array(_)) => return None, |
| skills list, skills sync | skills.rs:665 | None | list: None |
| skills list, skills sync | skills.rs:672 | None | list: None |
| sources browse | browse.rs:137,141,144,145,156,165,175 | ? | answer: ? on a missing value (7 sites) |
| sources connect | source_connect.rs:140,141,144,145,148,160,166 | ? | answer: ? on a missing value (7 sites) |
| sources list, decisions key list, phone status, decisions use, decisions key remove and 2 more | keyed.rs:247,248,258,260,264,280,281,295,308,312,322,323,324,325,329,342,355,358,369,380 | ? | answer: ? on a missing value (20 sites) |
| sources list, decisions key list, phone status, decisions use, decisions key remove and 2 more | keyed.rs:393 | None | answer: _ => None, |
| statusline, decide, decisions evaluate | piped.rs:23 | None | answer: return None; |
| statusline, decide, decisions evaluate | piped.rs:26 | ? | answer: ? on a missing value (1 site) |
| statusline, decide, decisions evaluate | piped.rs:27 | hand-off | runs the original: let declined = \|\| Some(crate::original::run_with_stdin(&args(), &input)); |
| swap | swap.rs:18,19,23,24,27,28,33,57,59,68,69,78,81,83,109,119,154,155,179 | ? | answer: ? on a missing value (19 sites) |
| swap | swap.rs:75 | None | answer: return None; |
| swap | swap.rs:79 | None | answer: None => None, |
| swap | swap.rs:85 | None | answer: None |
| swap | swap.rs:173 | None | answer: None, |
| swap | swap.rs:175 | None | answer: None, |
| swap | units/profile_paths.rs:234 | ? | answer: ? on a missing value (1 site) |
| tasks retry, tasks cancel | task_file.rs:21 | ? | unknown: ? on a missing value (1 site) |
| tasks retry, tasks cancel | units/format.rs:38 | ? | answer: ? on a missing value (1 site) |
| tasks, tasks show, gates, gates advise, gates resolve | units/format.rs:102,120 | ? | list_tasks: ? on a missing value (2 sites) |
| tasks, tasks show, gates, gates advise, gates resolve | units/format.rs:128,129,138,144,152,166 | ? | show_task: ? on a missing value (6 sites) |
| tasks, tasks show, gates, gates advise, gates resolve | units/format.rs:193,196,198,211 | ? | resolve_gate: ? on a missing value (4 sites) |
| tasks, tasks show, gates, gates advise, gates resolve | units/format.rs:199 | None | resolve_gate: return None; |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:136 | None | view_query: _ => return None, |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:457,501,519,540,547,561,563,580,582,584,586,590,603,622,630,631,648,649,663,681,683,688 | ? | answer: ? on a missing value (22 sites) |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:659 | None | answer: None => None, |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:700 | None | answer: _ => None, |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:707,708,712,739,741,746,747,749,750,767,771 | ? | list: ? on a missing value (11 sites) |
| tickets boards, tickets filters, tickets fields, tickets fields set, tickets views add and 8 more | tickets.rs:722 | None | list: _ => return None, |
| tickets show, tickets assign, tickets progress | ticket_item.rs:62,64,70 | ? | answer: ? on a missing value (3 sites) |
| tickets show, tickets assign, tickets progress | ticket_item.rs:73 | None | answer: _ => None, |
| tickets show, tickets assign, tickets progress | ticket_item.rs:98,106 | ? | show: ? on a missing value (2 sites) |
| tickets show, tickets assign, tickets progress | ticket_item.rs:203,228,248,267 | ? | write: ? on a missing value (4 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:297,300 | ? | read: ? on a missing value (2 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:310,313,316,327,331,332,334 | ? | update: ? on a missing value (7 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:552 | ? | project: ? on a missing value (1 site) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:561,567,568,570,579,580,597,609,612,620,621,622,632,633,638,643,644,645,650,663,668,669,678,679,690,692,705,706,711,730,738,746,752,756,774,794,798,803,808,816,842,843,846,847,855,859,866,867,875 | ? | answer: ? on a missing value (49 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:840 | None | answer: None |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:858 | None | answer: None => None, |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:889 | None | answer: _ => None, |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:896,900 | ? | listed: ? on a missing value (2 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:910 | None | listed: return None; |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:940 | ? | set_fields: ? on a missing value (1 site) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:959,967,971,974,975 | ? | add: ? on a missing value (5 sites) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:979 | ? | following: ? on a missing value (1 site) |
| tickets, tickets views, tickets views rename, tickets views remove, tickets follow and 4 more | ticket_views.rs:997 | ? | settle: ? on a missing value (1 site) |
| unarchive | units/profile_paths.rs:124 | ? | answer: ? on a missing value (1 site) |
| unregister | units/profile_paths.rs:288 | ? | answer: ? on a missing value (1 site) |
| update channel, update check, update revoked, update install | update.rs:41,46 | ? | answer: ? on a missing value (2 sites) |
| update channel, update check, update revoked, update install | update.rs:55 | None | answer: _ => None, |
| update channel, update check, update revoked, update install | update.rs:66,73 | ? | channel_command: ? on a missing value (2 sites) |
| update channel, update check, update revoked, update install | update.rs:294,306,307,314 | ? | install: ? on a missing value (4 sites) |
| usage | usage.rs:676,707,712 | ? | usage: ? on a missing value (3 sites) |
| vault bases | vault_bases.rs:74,78,90,93,104 | ? | answer: ? on a missing value (5 sites) |
| vault bases | vault_bases.rs:89 | None | answer: Err(_) => None, |
| vault bases | vault_bases.rs:91 | None | answer: Ok(_) => return None, |
| vault capture | units/profile_paths.rs:220 | ? | answer: ? on a missing value (1 site) |
| vault capture | vault_capture.rs:17,18,22,23,24,29,30,33,34,35,37,83,106,107,133 | ? | answer: ? on a missing value (15 sites) |
| vault capture | vault_capture.rs:103 | None | answer: return None; |
| vault context | project_context.rs:431,432,436,440,443,446,453 | ? | answer: ? on a missing value (7 sites) |
| vault goals | session_goals.rs:103 | ? | project_of: ? on a missing value (1 site) |
| vault goals | session_goals.rs:118,122,123,127,135,138,142 | ? | answer: ? on a missing value (7 sites) |
| vault health | vault_health.rs:68,72,76,86,93,95,119 | ? | answer: ? on a missing value (7 sites) |
| vault health | vault_health.rs:127 | None | answer: Resolution::Broken => None, |
| vault list | vault_list.rs:28,32,33 | ? | answer: ? on a missing value (3 sites) |
| vault list | vault_list.rs:85 | ? | listed: ? on a missing value (1 site) |
| vault mcp | vault_mcp.rs:20,22,38,39,44 | ? | answer: ? on a missing value (5 sites) |
| vault mcp | vault_tools.rs:191,192,196,206,210,211,218,230,239,243,246,266,317 | ? | run: ? on a missing value (13 sites) |
| vault mcp | vault_tools.rs:253 | None | run: None |
| vault mcp | vault_tools.rs:315 | None | run: return None; |
| vault mcp | vault_tools.rs:325 | None | run: _ => None, |
| vault mcp, decisions mcp | mcp_server.rs:37 | ? | say_tools: ? on a missing value (1 site) |
| vault mcp, decisions mcp | mcp_server.rs:219 | hand-off | runs the original: let _ = crate::original::run_with_stdin(&words, format!("{line}\\n").as_bytes()); |
| vault read | vault_read.rs:17,21,22,26,27,29 | ? | answer: ? on a missing value (6 sites) |
| vault save note, vault save decision | vault_save.rs:85,86 | ? | save_scope: ? on a missing value (2 sites) |
| vault save note, vault save decision | vault_save.rs:137,140,146,168,169 | ? | text_of: ? on a missing value (5 sites) |
| vault save note, vault save decision | vault_save.rs:248,253,266,279,301,305 | ? | note: ? on a missing value (6 sites) |
| vault save note, vault save decision | vault_save.rs:410,425,430,435,439,450,456,473,474,500 | ? | decision: ? on a missing value (10 sites) |
| vault save note, vault save decision | vault_save.rs:549,552,555,567,587,591,594,595,599,601,603 | ? | keep: ? on a missing value (11 sites) |
| vault save summary | vault_summary.rs:20,29,30,32,37,41,42,45,47,49,72,93,97,101 | ? | answer: ? on a missing value (14 sites) |
| vault search | vault_search.rs:256,259,263,275,279,281,284,285,287,288,291,293 | ? | answer: ? on a missing value (12 sites) |
| vault status, vault init | vault_layout.rs:90,94,108 | ? | answer: ? on a missing value (3 sites) |
| wait | wait.rs:62,67,69,80,88 | ? | answer: ? on a missing value (5 sites) |
| wake | units/profile_paths.rs:230 | ? | answer: ? on a missing value (1 site) |
| wake | wake.rs:18,22,23,24 | ? | answer: ? on a missing value (4 sites) |
| windows | tmux.rs:13,14 | ? | answer: ? on a missing value (2 sites) |
| worktrees create | worktree_create.rs:20,22,26,30,35,47 | ? | create: ? on a missing value (6 sites) |
| worktrees list | worktrees.rs:27 | None | answer: return None; |
| worktrees list | worktrees.rs:29,30,34,35,38,40,44,80,86 | ? | answer: ? on a missing value (9 sites) |
| worktrees list | worktrees.rs:36 | None | answer: return None; |
| worktrees list | worktrees.rs:79 | None | answer: None => None, |
| (any command clap or no unit takes) | main.rs:287 | hand-off | runs the original: original::run(&argv[1..]) |
| every command of units/cli_help.rs | units/cli_help.rs:23 | hand-off | runs the original: crate::help::answer(&call).unwrap_or_else(\|\| crate::original::run(&argv)) |
| every command of units/cli_help.rs | units/cli_help.rs:28 | hand-off | runs the original: _ => crate::original::run(&argv), |
| every command of units/format.rs | units/format.rs:23 | hand-off | runs the original: Some(Step::Run(call)) => answer(&call).unwrap_or_else(\|\| crate::original::run(&argv)), |
| every command of units/format.rs | units/format.rs:24 | hand-off | runs the original: None => crate::original::run(&argv), |
| every command of units/format.rs | units/format.rs:29 | ? | answer: ? on a missing value (1 site) |
| every command of units/git_path.rs | units/git_path.rs:20 | hand-off | runs the original: Some(Step::Run(call)) => answer(&call).unwrap_or_else(\|\| crate::original::run(&argv)), |
| every command of units/git_path.rs | units/git_path.rs:21 | hand-off | runs the original: None => crate::original::run(&argv), |
| every command of units/git_path.rs | units/git_path.rs:59 | None | answer: return None; |
| every command of units/git_path.rs | units/git_path.rs:62,65,66,67,84,93,101,102,104,106,127,148,158,163,183,185,196,198 | ? | answer: ? on a missing value (18 sites) |
| every command of units/git_path.rs | units/git_path.rs:145 | None | answer: None => None, |
| every command of units/mod.rs | units/mod.rs:46 | None | dispatch: _ => None, |
| every command of units/profile_paths.rs | units/profile_paths.rs:20 | hand-off | runs the original: Some(Step::Run(call)) => answer(&call).unwrap_or_else(\|\| crate::original::run(&argv)), |
| every command of units/profile_paths.rs | units/profile_paths.rs:21 | hand-off | runs the original: None => crate::original::run(&argv), |
| every command of units/release_notes.rs | units/release_notes.rs:22 | hand-off | runs the original: Some(Step::Run(call)) => answer(&call).unwrap_or_else(\|\| crate::original::run(&argv)), |
| every command of units/release_notes.rs | units/release_notes.rs:23 | hand-off | runs the original: None => crate::original::run(&argv), |
| every other command of units/format.rs | units/format.rs:64 | None | answer: _ => None, |
| every other command of units/release_notes.rs | units/release_notes.rs:73 | None | answer: _ => None, |
| shared (10 commands) | panel.rs:93,94,95,96,97,101,103,104 | ? | answer: ? on a missing value (8 sites) |
| shared (103 commands) | cloud_agent.rs:111 | ? | prod_gate_allowing: ? on a missing value (1 site) |
| shared (11 commands) | pending.rs:48,49,60,63,64,68,69,71,76,82 | ? | read: ? on a missing value (10 sites) |
| shared (11 commands) | pending.rs:80 | None | read: _ => None, |
| shared (11 commands) | pending.rs:89 | None | read: None => None, |
| shared (11 commands) | pending.rs:151,152,153,155,159,161,190 | ? | answer: ? on a missing value (7 sites) |
| shared (110 commands) | github_tickets.rs:66,69,70,71,72,75 | ? | origin: ? on a missing value (6 sites) |
| shared (110 commands) | github_tickets.rs:77 | None | origin: Err(()) => None, |
| shared (222 commands) | additional.rs:40,48,53,55 | ? | check: ? on a missing value (4 sites) |
| shared (222 commands) | adopt.rs:24,33,34,39,42,52,55,62,63,69,71,89,102,132,133,136,159,170,183 | ? | answer: ? on a missing value (19 sites) |
| shared (222 commands) | adopt.rs:36 | None | answer: return None; |
| shared (222 commands) | adopt.rs:164 | None | answer: None, |
| shared (222 commands) | adopt.rs:166 | None | answer: None, |
| shared (222 commands) | claude_background.rs:110,114,115,116,120,121,125,129,130 | ? | ensure_view: ? on a missing value (9 sites) |
| shared (222 commands) | git.rs:125,128,130 | ? | opened_checkout: ? on a missing value (3 sites) |
| shared (222 commands) | git.rs:144,147,148,152,153 | ? | selected_checkout: ? on a missing value (5 sites) |
| shared (222 commands) | open_session.rs:178,182,187,188,200,230,262 | ? | terminal: ? on a missing value (7 sites) |
| shared (222 commands) | open_session.rs:181 | None | terminal: None => None, |
| shared (222 commands) | open_session.rs:198 | None | terminal: None => None, |
| shared (222 commands) | open_session.rs:235 | None | terminal: _ => None, |
| shared (222 commands) | open_session.rs:300,301,302,303,308 | ? | answered: ? on a missing value (5 sites) |
| shared (222 commands) | open_session.rs:321 | ? | said: ? on a missing value (1 site) |
| shared (222 commands) | open_session.rs:390,393,394,395,398,405 | ? | project: ? on a missing value (6 sites) |
| shared (222 commands) | open_session.rs:421,423 | ? | open: ? on a missing value (2 sites) |
| shared (25 commands) | git_insight.rs:14,17,18,19,22,26,28,39,72,84 | ? | answer: ? on a missing value (10 sites) |
| shared (25 commands) | git_insight.rs:15 | None | answer: return None; |
| shared (25 commands) | git_insight.rs:45 | None | answer: None |
| shared (25 commands) | git_resolve.rs:23,27,28,32,33,35,60,75,76,91,135,136,137,147,157,158,180,184,212,213 | ? | answer: ? on a missing value (20 sites) |
| shared (25 commands) | git_resolve.rs:56 | None | answer: None |
| shared (25 commands) | git_resolve.rs:182 | None | answer: None |
| shared (25 commands) | git_sync.rs:17,18,19,23,30,32,33,34,49 | ? | answer: ? on a missing value (9 sites) |
| shared (25 commands) | git_text.rs:21,25,26,32,33,37,43,60 | ? | answer: ? on a missing value (8 sites) |
| shared (25 commands) | git_text.rs:146,148,151 | ? | message_input: ? on a missing value (3 sites) |
| shared (25 commands) | git_text.rs:181,187,190,194,196,219,242 | ? | pr_input: ? on a missing value (7 sites) |
| shared (25 commands) | git_write.rs:29 | None | answer: return None; |
| shared (25 commands) | git_write.rs:34,36,41,51,60,64,68,77,87,99,105,107,109,120,130,132 | ? | answer: ? on a missing value (16 sites) |
| shared (25 commands) | git_write.rs:47 | None | answer: _ => None, |
| shared (25 commands) | git_write.rs:152,153,157,176,178,194 | ? | branch: ? on a missing value (6 sites) |
| shared (25 commands) | git_write.rs:185 | None | checkoutHolder reads the session records: with any, the original decides. |
| shared (25 commands) | hook_fix.rs:15,17,26,30 | ? | answer: ? on a missing value (4 sites) |
| shared (25 commands) | hook_fix.rs:23 | None | answer: return None; |
| shared (25 commands) | hook_fix.rs:27 | None | answer: return None; |
| shared (327 commands) | dispatch.rs:70,90,94,103,106,115,120,121 | ? | prelude: ? on a missing value (8 sites) |
| shared (327 commands) | dispatch.rs:72 | None | prelude: return None; |
| shared (327 commands) | dispatch.rs:84 | None | prelude: Err(None) => return None, |
| shared (327 commands) | served.rs:90 | ? | refusal: ? on a missing value (1 site) |
| shared (48 commands) | antigravity_hook.rs:9 | None | answer: None |
| shared (48 commands) | hook_ask.rs:14 | ? | ask_guard: ? on a missing value (1 site) |
| shared (48 commands) | pane_died.rs:26,29,33,35,49,53,54,55,63,66,82 | ? | answer: ? on a missing value (11 sites) |
| shared (48 commands) | pane_died.rs:38 | None | answer: Err(()) => return None, |
| shared (48 commands) | pane_died.rs:58 | None | answer: None |
| shared (48 commands) | pane_died.rs:64 | None | answer: false => None, |
| shared (48 commands) | pane_died.rs:169,205 | ? | exit: ? on a missing value (2 sites) |
| shared (48 commands) | pane_died.rs:216 | None | Gone since it was read, or its lock held past the wait: core's error, the original's words. |
| shared (48 commands) | run_end.rs:51 | ? | wait_and_say: ? on a missing value (1 site) |
| shared (48 commands) | run_end.rs:107,112,115,119,132 | ? | wait: ? on a missing value (5 sites) |
| shared (62 commands) | decide.rs:272,273,274,281,296 | ? | scope: ? on a missing value (5 sites) |
| shared (62 commands) | decide.rs:285 | None | scope: _ => None, |
| shared (62 commands) | decide.rs:327,339,350,351,356,365,367 | ? | answer: ? on a missing value (7 sites) |
| shared (62 commands) | decision_evaluate.rs:516,528 | ? | answer: ? on a missing value (2 sites) |
| shared (63 commands) | record_scope.rs:75,85,91,96,106 | ? | of: ? on a missing value (5 sites) |
| shared (63 commands) | record_scope.rs:127,130,131,132,133,145 | ? | own_folders: ? on a missing value (6 sites) |

<!-- inventory:end -->
