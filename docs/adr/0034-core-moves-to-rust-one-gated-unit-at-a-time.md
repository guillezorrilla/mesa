# ADR-0034: Core moves to Rust one gated unit at a time, through rust-anything

Status: accepted
Layout: the paths below are as of this decision; ADR-0036 moved them (rust/app is rust/mesa-cli over rust/mesa-core, packages/core/rust/<unit> is rust/crates/<unit>), and each port is now checked by its own `tests/cases.rs` over its recording, without rust-anything.
Date: 2026-12-07

## Context

The owner asked to move `packages/core` and `packages/cli` to Rust. `rust-anything analyze` (5.2.0, 2026-12-07) maps core as 58,941 source lines in 721 files and 68 units (19 ready, 49 caution, 0 blocked) and the CLI as 9,452 lines in 24 units (15 ready, 9 caution). Almost every core folder sits in one import cycle, 16 of the CLI's 24 units import `@mesa/core`, `zod` (38 units) has only a partial Rust match, and no crate rewrites YAML while keeping its comments. A rewrite in one go could not be reviewed or checked against what Mesa does today.

rust-anything ports one unit at a time and checks each against the original: `record` runs the TypeScript on generated inputs, given inputs and the unit's own tests and saves what it returns and throws; `diff` replays every case against the Rust; `gate` adds fmt, clippy, cargo test, no unported stubs, no recorded answers pasted in, and fresh inputs the recording never saw.

## Decision

- Core moves unit by unit: `bridge`, `record`, port `src/port.rs`, `build`, `diff`, `shadow`, `gate`. A unit's crate lives in `packages/core/rust/<unit>/` beside the TypeScript it ports, with its recording (`cases.jsonl`) and its generated napi bindings (`index.cjs`, `shadow/`), which Biome leaves alone. Ports that read JSON lines share `packages/core/rust/js-json`, which parses as V8's `JSON.parse` does (lone surrogates, numbers past f64, -0, repeated keys).
- A port is done when `rust-anything gate` passes. CI's `native` stage runs it on every port with held-out inputs off, so the run repeats: a pull request that changes a ported TypeScript file must re-record and keep the Rust matching, or it fails.
- The TypeScript stays what runs and stays the source of truth: no unit is switched on (`rust-anything enable`) yet. Mesa.app's bundled CLI and `pnpm build` ship no `.node` today, and switching on needs the release to build, sign and notarise one per architecture; that is its own pull request, with a bench that shows the unit is worth it.
- A change to a ported unit goes to the TypeScript first, then the port, until it is switched on.

## Evidence

- First wave, 2026-12-07, on the owner's machine: `src/agents/claude/stream/events.ts` 538/538 recorded cases, `src/agents/codex/appserver/events.ts` 621/621, `src/release/notes.ts` 474/474 (two where the TypeScript throws, on a `### toString` heading with notes). Each gate passed 19 of 19 checks; recorded line coverage 100%, 100% and 77% (the rest is `changelogNotes` and `whatsNew`, kept in TypeScript because they take a callback and throw `MesaError`).
- `rust-anything bench`, the same day, timed as callers call them, napi crossing included: `parseStreamLine` 1,851 ns in TypeScript against 2,224 ns in Rust (1.2x slower), `parseAppServerLine` 1,821 against 1,956 (1.1x slower), `requestKey` 9 against 203 (23x slower), `parseChangelog` 1,144 against 4,500 (3.9x slower). A call this small costs more to cross than to run, which is why none is switched on.
- Timing 23 `mesa` commands five times each on a throwaway profile (2026-12-07): every command took 240 ms or more against 25 ms for bare `node -e 0`; the CPU profile of where that goes was not taken.

## Consequences

- Changing a ported unit needs a Rust toolchain and rust-anything 5.2.0 (`cargo install rust-anything --locked --version 5.2.0`); `pnpm verify native` says so when it is missing.
- Each ported unit has two implementations until it is switched on, held together by its recording.
- Speed comes only from bigger units, where one call does enough work to pay for the crossing, or from a Rust entry point that owns the process; porting leaf functions alone makes Mesa slower. The next wave picks units by bench, not by the analyze ranking.
- JavaScript quirks are ported as they are: a heading or method named after an `Object.prototype` key behaves in Rust as it does in TypeScript.
