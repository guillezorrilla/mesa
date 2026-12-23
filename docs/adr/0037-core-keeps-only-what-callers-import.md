# ADR-0037: packages/core keeps only the TypeScript its callers import

Status: accepted
Date: 2026-12-15

## Context

ADR-0035 made `mesa` the Rust binary and ADR-0036 put its logic in `rust/mesa-core`. packages/core still held the Node implementation of every command (the services, `createMesa`, the stores, the agents' runners, tmux), about 125,000 lines of TypeScript that no shipped code ran. Its callers were the desktop app (`@mesa/core` for types, `@mesa/core/browser` for pure functions), the phone app and the broker (`@mesa/core/phone`, `@mesa/core/browser`), the app's and scripts' tests (`@mesa/core/testing`), `scripts/` (core's dist), the Tauri updater (`include_str!` of `update/feeds.ts`), and the Rust and Swift tests that read `templates/vault-AGENTS.md` and `phone/protocol/vectors.json`.

## Decision

- packages/core keeps what those callers reach and nothing else: each declaration a caller imports, with what it references, types included, and the tests of that code. Every other file, declaration, test and fixture is deleted.
- The entry files list only what callers import: `index.ts` (types only, since the 2026-12-15 amendment), `browser.ts`, `phone/protocol/index.ts` and `testing/index.ts`. `@mesa/core/paths` goes (its reader was packages/cli's `mesa.ts`), and so do the dependencies only deleted code used: defuddle, linkedom, semver, ws, @types/semver and @types/ws.
- Types the app read as `ReturnType<typeof someService>` are written out, so a type import no longer keeps a service: `AutomationStatus`, `WeeklyRewind`, `DecisionStatus`, `DecisionDeliveryStatus`, `HooksStatus`' `antigravity` and `ImportListRow` in core, and `ReviewStarted` and `PrMerged` in `apps/desktop/src/lib/client/projects/prs.ts`, which read `Mesa`. Each was checked equal to the inferred type with tsc before the services went.
- `scripts/vault/capture-model.mjs` and `pnpm vault:capture-model` go: the script imported `agents/mesa-mount.js`, deleted by #1239, so it no longer ran.
- A file goes into packages/core only when an app, a script or a test imports it. New logic goes in `rust/mesa-core` (AGENTS.md).

The cut was found with a declaration-level reachability pass over the import graph (Babel's parser, names resolved through re-exports): roots are what the files outside packages/core import from it; a test survives, cut to its cases, when everything it calls survives; a `@mesa/core/testing` helper stays only when it reaches nothing else that would otherwise go.

## Consequences

- packages/core is the TypeScript the apps share: the CLI's JSON types the app renders, the pure functions the webview and the phone bundle, the phone protocol, and the test fakes. It no longer describes how a command runs; `rust/mesa-core` does.
- `scripts/phone/reply-latency.mjs` is the one script left that imports core's dist (`@mesa/core/phone` and the testing fakes). The decisions measurement scripts and the TypeScript Faro they measured went in the 2026-12-15 amendment.
- Some kept files hold only types now (`doctor/doctor.ts`, `pr-events/pr-events.ts`, `decisions/service.ts`, `reports/report-delivery.ts`). They keep their paths, so the app's imports do not change.
- ADRs and spikes that name deleted files are history and stay as written. `docs/receipts.md` no longer has a TypeScript golden test behind it.

## Evidence

- Before (efcb9ae8): packages/core held 1,130 files, 1,042 of them TypeScript, 125,160 lines (722 source files, 75,330 lines; 320 test files, 49,830 lines).
- After: 568 files, 508 of them TypeScript, 26,697 lines (419 source files, 21,242 lines; 89 test files, 5,455 lines).
- Deleted by folder (TypeScript and fixtures, lines): sessions 28,313; vault 7,261; logs 6,938; sources 6,263; prs 6,088; phone 5,866; decisions 4,560; tickets 3,745; git 2,972; testing 2,581; agents 2,415; worktrees 2,386; the rest under 1,700 each. At the root, `mesa.ts` (`createMesa`) and `context.ts` went.
- `sh scripts/verify.sh checks` (lint, check:version, build, typecheck), `sh scripts/verify.sh test` (316 files, 1,306 tests pass) and `sh scripts/verify.sh mobile` (expo-doctor, 20 of 20 checks) pass after each commit. `native` was not run: nothing under `rust/` changed.

## Amendment, 2026-12-15: the decisions measurement scripts retire

The owner retired `scripts/decisions/` (`evaluate`, `paired`, `concurrency`, `lib`) and its four package.json scripts (`decisions:evaluate`, `decisions:paired`, `decisions:paired:check`, `decisions:concurrency`). They measured the TypeScript Faro, which no longer ships; Faro's gates and measured numbers stay as ADR-0019 and `docs/spikes/decision-assistance-evaluation.md` recorded them. The same reachability pass then took the code only they kept: the decide and rules backends, the evaluation corpus and scorer, the agents' screen, result, transcript and listing readers, the Claude stream and Codex app-server runners, the session store, the lib helpers under them, and the testing fakes and fixtures only their tests used. `index.ts` no longer exports `envRunner` or `keychainStore`, `build-fixtures.mjs` goes (no testing helper reads a fixture now), and so does the `yaml` dependency.

- Before (02e5a3d4): packages/core held 568 files, 508 of them TypeScript, 26,697 lines (419 source files, 21,242 lines; 89 test files, 5,455 lines).
- After: 449 files, 419 of them TypeScript, 17,760 lines (360 source files, 14,883 lines; 59 test files, 2,877 lines).
- `pnpm verify checks`, `pnpm verify test --project unix --shard=1/3`, `2/3` and `3/3` (95, 95 and 94 files; 466, 413 and 301 tests), `pnpm verify mobile` (20 of 20) and `pnpm verify native` (1,485 Rust tests pass, 15 ignored; the Swift vectors tests pass) all pass.
