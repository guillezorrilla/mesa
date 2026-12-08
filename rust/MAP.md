# Rust port map

Goal: one pure-Rust `mesa` binary for the CLI and the Node side of core; `@mesa/core/browser`
and `/phone` stay TypeScript (ADR-0034, PR #1277). Measured state: `rust-anything map --write`.

## Rules

- `app record` and `app replay` run only in CI (`rust-app-record.yml`, `rust-app-replay.yml`): both
  run the original `mesa` with the environment they get. Locally, build `rust/app` and run it with
  `node` off `PATH`, so a fallback fails instead of running.
- `app wire` writes absolute crate paths into `rust/app/Cargo.toml` and `rust-anything.json`:
  make them relative to `rust/app` before committing.
- `rust/app/commands.json` is the command table as data, written by `commands.mjs` from
  packages/cli; regenerate it after changing a command (CI checks it).

## Units

| Unit | Crate | Answers | State |
| --- | --- | --- | --- |
| Claude stream parser | packages/core/rust/claude-stream-events | (library) | gated, not wired |
| Codex app-server parser | packages/core/rust/codex-appserver-events | (library) | gated, not wired |
| Changelog parser | packages/core/rust/release-notes | (library) | gated, not wired |
| Help | packages/cli/rust/cli-help | `--version`, the command list, an unknown command, every `--help` | wired |
| Agent reference (`help`, `help --agent`) | | | open: `CommandReference` comes from @mesa/core, which the bridge cannot read |

## Next

Commands that only read the profile (`--json` cases with no effects), one command group per wave.
