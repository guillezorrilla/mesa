# ADR-0017: CI on GitHub Actions, one version, and signed releases with the CLI inside the app

Status: accepted, amended (below) and 2026-12-23 (mesa for Linux, ADR-0049)
Date: 2026-10-02

## Context

#431. The repo went public (#430), so GitHub Actions on macOS is free and the `verify` check can gate `main`. A release has to be a real install: a signed, notarised DMG that Gatekeeper opens without a warning, an update archive for the updater (#429), and a `mesa` command that works without a Node install or this repo. Until now the app ran `node packages/cli/dist/mesa.js` from the workspace it was built in (`bridge.rs`). The Rust crate depends on `objc2`, so nothing builds on Linux.

## Decision

**CI.** `.github/workflows/ci.yml` runs `pnpm verify`'s stages (`scripts/verify.sh checks|test|mobile|native`) as parallel jobs for every pull request and push to `main`, with no path filters: `checks` (lint, version, build, typecheck), `test` (vitest's `unix` project in three shards) and `mobile` (expo-doctor) on `ubuntu-latest`, and `native` (cargo test, swift test and vitest's `macos` project) on `macos-latest`, the only stage that needs a Mac. A last job named `verify` needs them all and fails unless each succeeded; it is the required check in protect.sh's `main` ruleset. `vitest.config.ts` lists the files that need macOS (the tmux backend's: Linux's `sh` does not exec its last command, so tmux names another pane command). Every action is pinned to a full commit SHA, and Dependabot updates the pins weekly. The `checks` stage builds before it typechecks, because the typecheck reads the built core; a `test` stage builds core and the CLI first, because some tests run them. `.github/workflows/codeql.yml` is code scanning: JavaScript/TypeScript and the workflows on every pull request and push, Swift (`apps/mobile/targets`, a macOS runner) only when those files change, and weekly.

**One version.** `apps/desktop/package.json` holds it, and `tauri.conf.json` reads it from there (`"version": "../package.json"`). `scripts/release/version.sh X.Y.Z[-beta.N]` writes it into every `package.json`, `Cargo.toml` and `Cargo.lock`. `--check` (run as `pnpm check:version`, a step of `pnpm verify`) fails on any drift. `vX.Y.Z` is a stable release and `vX.Y.Z-beta.N` a beta prerelease. `CFBundleVersion` is `git rev-list --count HEAD`, which only grows because `main` keeps a linear history.

**The CLI inside the app.** esbuild bundles the CLI into one ESM file. Node 26's `--build-sea` turns it into a single executable application, built from pinned and checksummed nodejs.org binaries. The SEA config's `executable` field builds the x64 slice on an arm64 Mac, and `lipo` joins the two slices. Tauri's `externalBin` stages the result as `Contents/MacOS/mesa`, and release builds of the app run that copy (debug builds still run the workspace's node). Inside the executable (`node:sea`'s `isSea()`):

- the version and the vault template are assets;
- `self` is `[process.execPath]`;
- the skill library is assets, unpacked to `~/.mesa/.skills/` and rewritten whole when the version changes. Projects symlink into the library, so it must be a real folder at a fixed path.

**Signing.** There is one universal build (`tauri build --target universal-apple-darwin`) with the hardened runtime. `Entitlements.plist` grants V8's `allow-jit` and `allow-unsigned-executable-memory`, since ADR-0067 `device.audio-input` for hands-free, and nothing else: no `get-task-allow`, no sandbox. Tauri signs both executables with a Developer ID Application certificate and notarises and staples the app. `sign.sh` then signs, notarises (`notarytool` with an App Store Connect API key, not an Apple ID password) and staples the DMG. The build fails unless `spctl`, `stapler validate` and the entitlement checks pass. The release-only config (`externalBin`, update archives, the updater public key) is in `tauri.release.conf.json`, so `cargo test` and `tauri dev` need no sidecar or keys.

**Release.** `scripts/release/{version,build,sign,publish}.sh` behind `pnpm release:*` are the only release steps, run the same by a person and by `.github/workflows/release.yml`. Locally, `env.sh` fills unset variables from the login Keychain (service `mesa-release`), else from a gitignored `.env.release.local`. In CI they come from the `release` environment, which only the owner approves and which deploys only from `v*` tags. Only the owner can push a `v*` tag. The workflow reuses `ci.yml`, imports the certificate into a temporary keychain that an `always()` step deletes, and attests build provenance for the DMG and the update archive. It publishes with the owner's fine-grained token (`RELEASE_TOKEN`, Contents on this repo only): GitHub allows a release on a protected tag only for an actor that may create the tag, and a personal repo's ruleset cannot list GitHub Actions as a bypass actor (tried 2026-10-02: HTTP 422). A beta also replaces `latest.json` on the fixed prerelease `beta`, the beta channel's feed for #429.

There is no Homebrew cask (the owner, 2026-10-02): the DMG is the one way to install, and the in-app updater (#429) reading `latest.json` is the way to update. A terminal reaches the CLI through a link to `Contents/MacOS/mesa`.

## Evidence

On 2026-10-02 an ad-hoc build (`APPLE_SIGNING_IDENTITY=- pnpm release:build`) on the owner's arm64 Mac produced a 99 MB universal DMG. `mesa --version` and `arch -x86_64 mesa --version` from the bundle both printed 0.1.0, and both executables carried the hardened runtime and exactly the two entitlements. In a throwaway HOME, the bundled `mesa` unpacked the skills and wrote the vault template byte for byte. Its hook commands named the executable itself. Opened from Finder with launchd's PATH, the app's `mesa` children got the login shell's PATH (Homebrew, `~/.local/bin`, nvm). Run from the mounted DMG, the app showed the move-to-Applications warning. An `--build-sea` probe showed that Node 26 runs an ESM main with top-level await, and that `process.argv[1]` is the executable, so `argv.slice(2)` is unchanged.

## Consequences

The DMG is about 100 MB, mostly two copies of Node. A release needs Apple's yearly developer membership and the secrets listed in `docs/release.md`; losing the updater key means no installed copy can update again. `~/.mesa/.skills` is a dot-folder beside the profiles; `otherProfilesSessions` reads it as a profile with no sessions. Node's version for the executable is pinned in `build.sh` apart from `.nvmrc` (24, the development Node), so updating either one is a deliberate change.

## Amendment 2026-10-03: build number and attributions are assets (#478)

The single executable also carries `build`, the commit count that is the app's `CFBundleVersion`, and `attributions.json`, which `scripts/release/licenses.mjs` writes: the pinned Node's `LICENSE` (now extracted from its tarball too), the production npm packages of `@mesa/cli` with its workspace packages and of `@mesa/desktop`, the app's Rust crates (normal dependencies, for both Mac targets), and the vendored skills with a `LICENSE` or `NOTICE`. `mesa about --json` returns them, and the app's About Mesa screen reads them through it, so the file never enters the frontend bundle. Outside the executable the build is `dev` and the list is empty with a note. The macOS app menu's About Mesa opens that screen instead of the native panel.

## Amendment 2026-10-03: typed PR titles and release notes from them (#517)

Pull request titles, the squash commits on `main`, are `type(area): summary` (Conventional Commits with the domain as scope; AGENTS.md). A second required check, `pr-title`, checks them. It lives in its own workflow, `.github/workflows/pr-title.yml`, not in `ci.yml`: it must re-run when a pull request is retitled (`edited`), and an `edited` trigger in `ci.yml` would cancel a running `verify` (its concurrency group) or, skipped, report a passing `verify` over a failed one. Dependabot's titles are typed as `build(deps): ...`. `scripts/release/notes.mjs` groups the subjects since the previous tag into a version's section, `pnpm release:version` writes it into `CHANGELOG.md` for the bump pull request, and `publish.sh` publishes that section as the release notes instead of GitHub's generated ones, which stay the fallback.

## Amendment 2026-10-11: release notes from change files, shown in the app (#639)

Release notes are written for the people who use Mesa, not derived from pull request titles, which read as developer shorthand. Each user-visible pull request adds a change file, `changes/<slug>.md` (front matter `type: added | changed | fixed`, then the note), the pattern Changesets, towncrier and GitLab use; Mesa ships one version, so `scripts/release/notes.mjs` reads the files itself instead of taking a dependency. `pnpm release:version` collects them into a Keep a Changelog section (Added, Changed, Fixed), each line ending with the pull request found from the commit that added the file. A stable release deletes them; a beta keeps them, so the stable release lists everything. The `pr-title` check fails a `feat`, `fix` or `perf` pull request without a change file unless it has the `no-release-note` label, and re-runs on `labeled` and `unlabeled`. The executable carries `CHANGELOG.md` as an asset, so the app shows a version's notes in its Notifications menu offline (CONTEXT.md, Release note). Sections up to 0.2.11 stay as written from pull request titles; the reader maps their Features to added, Performance and Breaking changes to changed, Fixes to fixed, and drops Other.

Evidence: `scripts/release/notes.test.ts` (grouping, pull request lookup, stable deletes, beta keeps, a bad type names its file, and a section the core parser reads back), a beta then stable `pnpm release:version` in a scratch worktree, and `inbox.test.ts` for the notices.

## Amendment 2026-11-13: parallel CI stages and an advanced CodeQL workflow (#1106)

`verify` was one `macos-latest` job of about 11 min 20 s (PR #1101's run: 1 min 40 s setup, 50 s lint and build, 7 min 8 s vitest, 30 s expo-doctor, 25 s cargo test, 50 s swift test), and CodeQL's default setup analysed Swift on every pull request for 13 to 18 min, of which its autobuild spent about 14 searching the repo before building the one Swift package. macOS runners are also the scarce ones (five at once for the account), so a queue of pull requests waited on them. The stages now run in parallel and only `native` takes a Mac (CI section above); vitest's files run about four times faster on Linux, the lock-wait tests most (`send.test.ts` 35 s on macOS, 9 s on Linux). CodeQL builds the Swift package itself (`swift build --package-path apps/mobile/targets/notifications`). Measured times are in PR #1108.

## Amendment 2026-12-15: the Rust checks on Linux, a Mac only for Mac code

A pull request waited on `native`, the one job that needs a macOS runner. On 2026-12-15, 5 of its last 19 jobs got no runner within GitHub's 15 minutes and were cancelled, which failed `verify` ("The job was not acquired by Runner of type hosted"); the ones that ran took 5 to 9 minutes, while every other job took under 2.

`rust-lint` (fmt, clippy) and `rust-test` (every test of the `rust/` workspace) now run on `ubuntu-latest`. The whole workspace passes there: it runs Mac tools by name, and its tests fake them. `native` (the Tauri crate, the push extension, and the Rust tests again on macOS) runs on every push to main and release, and on a pull request only when `mac-changed` finds a file in its list: `src-tauri`, the Swift targets, the files their tests read, the Rust modules that are Mac-specific, and the CI scripts. `verify` accepts a skipped `native` only when `mac-changed` succeeded and found none; a list that cannot be read fails it. A newer push to main cancels the run before it, so merges do not queue for Macs.

The limit: a Rust change outside that list that breaks only on macOS is found on main, after the merge, not on its pull request. A module that starts to depend on macOS goes in the list. The owner's Mac is not used as a runner: the repo is public, and a pull request could run code on it.

## Amendment 2026-12-22: a Mac only when it is needed, and only the Mac parts on a pull request (#1585)

This replaces what the amendment of 2026-12-15 says about when `native` runs and about a list that cannot be read. On a pull request that touched Mac code, `native` took 16.9 min (run 51210043242), 855 s of it the whole Rust suite that Linux runs in the same pull request. On main, 4 of the last 5 `native` jobs looked at got no Mac within GitHub's 15 minutes.

`mac-changed` in `ci.yml` now answers with a `scope`:

| What runs | On the Mac |
|---|---|
| A pull request without Mac code | nothing (`none`) |
| A pull request with a file in `MAC_PATHS` | `verify native` and `verify rust-mac`: mesa-core's unit tests and the app cases of the Mac parts (`mac`) |
| A push to main that changed Rust, Mac code or CI itself | `verify native` and the whole suite (`all`) |
| Any other push to main | nothing (`none`) |
| A release, a run by hand, or a list that cannot be read | the whole suite (`all`) |

Linux still runs the whole suite every time. The paths have one owner, `MAC_PATHS`, and the app cases one, the `rust-mac` stage of `scripts/verify.sh`, where cargo fails on a name that is no test. `verify` accepts a skipped `native` only for `none`. A push to main is compared with the last green run on main, not with the push before it, so what a replaced or failed run left unchecked is checked by the next one. A release by hand (`pnpm release:publish`) does not go through CI, as before.

`native-retry.yml` runs a `native` job on main again, 3 times at most, when GitHub cancelled it with no runner and no step, and only while no newer push is there to check the same changes. A job that had a Mac is never retried. It checks out nothing and holds `actions: write` alone.

Measured on `macos-latest` (3 cores, 7 GB) on 2026-12-22:

- The short job on a pull request took 7.2 min (run 51227387379): 66 s for `native` and 248 s for `rust-mac`, 108 s of that building.
- The built suite, one test binary after another, took 708 s and passed. Side by side it took 413 to 475 s with 3 at once and 356 to 427 s with 6, but a test failed in 1 of 3 rounds with 3 and in both with 6, a different one each time but for one (run 51225504104). It stays one after another. The whole suite is therefore no faster than before; it runs less often.

The limit is the one of 2026-12-15, a little wider: a change that breaks only on macOS, in a test outside `rust-mac`, is found on main.

## Amendment 2026-12-23: rust-test in four parts

`rust-test` took 6.7 to 7.5 minutes and was the slowest check of a pull request: about 110 s of building, then 190 test programs one after another for 290 to 320 s. It now runs as four jobs, `verify.sh rust-test 1/4` to `4/4`. A part has every fourth test file by name, read from cargo, so a new file is in one without a list to keep, and it builds only its own; the first has the unit and doc tests too. Side by side on one machine stays ruled out (the amendment of 2026-12-22): here each part has a machine of its own. Three parts would have split the same files unevenly, 75, 141 and 96 s, against 63 to 90 s with four. `rust-lint` and each part stop after 10 minutes, as a test that hung had run for 20 (run 51441959100).

## Amendment 2026-12-25: the app cases are one test program (#1730)

`native` on main took 28 to 32 minutes, 25 of them `rust-test`: 215 test programs, one after another. A program leaves cores idle while its longest case ends, and each of the 190 files of app cases built `common` again.

The Mac's failures on main were looked at one by one. None was a fault of Mesa on macOS:

| Run | What failed | Why |
|---|---|---|
| 51424396621, 51449458671, 51464109351, 51474793706 | `the_phones_listener_is_a_unit_while_a_phone_is_paired` | The case compared a name that Mesa cuts to 64 characters with the runner's own, which is longer. Fixed in #1614. |
| 51641917403 | `a_named_bot_is_set_up_in_its_first_chat` | It read the bot's brief while the stand-in for claude was still writing it. The brief now comes in one move. |
| 51450376380 | no step | GitHub lost the runner while the job was being set up; no test had started. |

This replaces what the amendments of 2026-12-22 and 2026-12-23 say about one test program after another and about how the parts are made. Side by side was ruled out as a case failed in most rounds, a different one each time. Then 3 to 6 programs each ran a case for every core, up to 18 cases on 3 cores; now one pool holds all cases to two for each core. The unsteady ones it showed waited for too little or wrote a file in pieces, and are mended.

The app cases are now one program, `rust/mesa-cli/tests/app.rs`, which names each file; `verify.sh` fails on a file that is not named there. `verify.sh` runs two cases for each core, as half of a case is waiting for a program it started, and picks files by their module. The parts of `rust-test` take every nth file by name, and the first has the tests of the other crates.

Measured on a Mac with 12 cores: building the workspace's tests with 3 jobs took 78 s before and 32 to 62 s after. The program's 2,149 cases took 689 s with 3 threads and 326 to 370 s with 6, about 1,100 s of processor time each. That processor time is the limit: a case of the company library runs git up to 490 times, and starting a program costs macOS several times what it costs Linux. Three cores cannot run the whole suite in 5 minutes. Tried and left out: optimising Mesa's crates for tests (32 s of building became 118 s) and only their dependencies (no gain).

## Amendment 2026-12-27: run the app cases by name on separate runners (#1747)

The target is under 300 seconds at p90 per workflow and event. Measure creation to completion, including queues and reruns, using the 18th shortest of the latest 20 successes. Count failures and cancellations alongside them. At the start of this change the pull request p90 was 429 s (20 successes, 4 failures, 6 cancellations). On main it was 2,724 s (20 successes, 7 failures, 78 cancellations).

On main [run 52157523410](https://github.com/guillezorrilla/mesa/actions/runs/52157523410), native waited 2 s for a Mac and ran for 1,333 s. The app cases alone took 930 s. On [release 1.6.3](https://github.com/guillezorrilla/mesa/actions/runs/52185105890), native waited 3 s and ran for 1,346 s, including 76 s for the JavaScript setup. In a clean checkout with no Node, pnpm or node_modules, the Tauri tests, hostile preview and Swift tests passed in 94 s locally.

For a full run, one Mac runs those native checks and the Rust workspace's unit and doc tests. Four others each take every fourth test name from the app test binary, spreading the cost of the larger families. Linux uses the same parts and its own unit job. A Mac pull request keeps its existing scope, with native and rust-mac in parallel. The matrices finish all parts even on failure. The required verify job still needs all of them. A main retry takes one native job that got no runner per attempt, within the existing three-attempt limit.

The sorted union of the four actual libtest lists matched the unfiltered list on both macOS and Ubuntu 24.04, 2,234 names each. This includes the fake signer helper in common. The Codex fixture now publishes its arguments together because a reader saw just the first two lines under load. The tradeoff is runner availability. One full run can occupy five Macs, so measure queue time as well as execution before judging the change.

Local runs of the four app parts after the fixture fix on Mac took 82, 74, 94 and 129 s with six test threads. In Docker on Ubuntu the four parts took 62, 65, 67 and 75 s with eight threads, then the changed Codex cases passed again. Each platform ran 2,232 tests with the same two ignored. These times exclude compilation, are from one machine with other work running and do not establish hosted p90.

## Amendment 2026-12-27: one Mac for verification, full Mac repeat nightly

The five jobs competed for runners. On [main](https://github.com/guillezorrilla/mesa/actions/runs/52236017790) the first Mac started in 3 seconds, three waited 303 to 304 seconds and the fifth was still waiting after ten minutes. The [preceding run](https://github.com/guillezorrilla/mesa/actions/runs/52235842924) got four Macs in 3 seconds. Capacity varies. A single Mac previously took 930 seconds for the app cases alone.

The owner chose to move the full Mac repeat off the release and merge paths. Linux still runs all portable tests every time. One Mac runs the selected stages in order, retaining an earlier failure. The separate build and protected signing jobs of a release still require Macs.

| Event | Mac verification |
| --- | --- |
| Pull request or push to main | Only the affected stages. Compare main with the last successful push, counting both names of a rename. |
| Tag, dispatch from a tag, unreadable or possibly truncated diff | Desktop, Swift and Mac-specific Rust checks. |
| Nightly at 09:37 UTC or dispatch from a branch | Desktop, Swift and the entire unsharded Rust suite including units, docs and app cases. |

The desktop stage exercises Tauri and real WebKit. Swift checks CryptoKit against the shared vectors. The Rust stage runs mesa-core units and the app modules in scripts/verify.sh. Add new platform paths in mac-changed. The CI rule tests check the Rust files with target conditions. A regression that only appears on macOS in an otherwise portable case can now escape until the nightly run. Inspect a failed nightly before releasing a fix to the affected code.

On one local Mac with warm builds and six app threads, desktop took 17 s, Swift 2 s and the expanded Rust stage 50 s (424 app cases, 60 more than before). Runner provisioning, cold compilation, approvals and signing are outside that measurement. Report end-to-end p90 separately for each event, including the nightly run.

## Amendment 2026-12-28: retry verified Mac capacity failures (#1865)

On [v1.6.5](https://github.com/guillezorrilla/mesa/actions/runs/52255016308), signing lost eight Macs in a row. On [v1.6.6](https://github.com/guillezorrilla/mesa/actions/runs/52370928488/attempts/1), both desktop compilation and native verification lost theirs. In each case GitHub cancelled the job with runner ID 0, no steps and the hosted runner acquisition error. A cancellation alone can also mean someone stopped the work.

`native-retry.yml` now reads check annotations with `checks: read` alongside `actions: write`. It checks out nothing. Only a confirmed loss on the latest failed attempt qualifies, up to three retries. On main it still retries only `native` and its dependents. For a tag push or dispatch it retries failed Release jobs together, since two Macs can be lost at once. Any independent failure stops it. A newer Release run supersedes all older runs ([ADR-0063](0063-release-from-tag.md)). Signing still requires the owner's approval each time. See [the runbook](../release.md#when-a-release-stalls-or-fails) and the workflow cases in `scripts/ci-rules.test.ts`.
