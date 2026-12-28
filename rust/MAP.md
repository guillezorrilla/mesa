# Rust map

`mesa` is one pure-Rust binary for the CLI and the Node side of core; `@mesa/core/browser` and
`/phone` stay TypeScript (ADR-0034, ADR-0035). The layout is ADR-0036's.

## Rules

- One Cargo workspace, `rust/Cargo.toml`, with one `Cargo.lock`. `cargo test --workspace` in
  `rust/` runs everything (`pnpm verify native`).
- The app cases are `rust/mesa-cli/tests/cases` (first recorded from the Node CLI, now kept by
  hand), run by `cargo test` as `rust/mesa-cli/tests/app_<family>.rs` over `tests/common/mod.rs`,
  in an invented home with no `node` and refusing fakes. A new case is a `case(...)` line in its
  family's file (its arguments and exit code) and the expected `<name>.stdout` and `<name>.stderr`
  it prints, written by hand; a missing one means empty. Nothing records or replays.
- A ported crate under `crates/` keeps its recording, `cases.jsonl`, and `tests/cases.rs` holds the
  port to it through `crates/recorded-cases`.
- `rust/mesa-core/commands.json` is the command table as data and its owner: a new or changed
  command edits it by hand; scripts/release/version.sh writes and checks its `version`.
- packages/cli is gone: no Node runs in the CLI, `mesa phone serve` included (ADR-0035).

## Crates

| Crate | Holds |
| --- | --- |
| mesa-cli | The `mesa` binary: clap's argv (`cli.rs`) routed to mesa-core, and the app cases as its tests |
| mesa-core | Mesa's logic, by domain (below); build.rs embeds the skills, CHANGELOG.md and the licence list |
| crates/claude-stream-events | Rust port of `src/agents/claude/stream/events.ts` |
| crates/cli-help | Rust port of `src/help/usage.ts` |
| crates/codex-appserver-events | Rust port of `src/agents/codex/appserver/events.ts` |
| crates/defuddle | Rust port of Defuddle 0.19.4's extraction as `src/sources/web.ts` calls it, over the html-markdown unit's linkedom |
| crates/diff-lines | Rust port of `src/git/diff-lines.ts` |
| crates/format | Rust port of `src/lib/format.ts` |
| crates/git-path | Rust port of `src/git/path.ts` |
| crates/html-markdown | Rust port of `src/sources/html-markdown.ts` |
| crates/js-json | JSON.parse as V8 runs it, shared by the ports that read JSON lines |
| crates/profile-paths | Rust port of `src/profile/paths.ts` |
| crates/recorded-cases | A ported crate's recorded cases (cases.jsonl: what its TypeScript original returned and threw), run against the port as cargo tests |
| crates/release-notes | Rust port of `src/release/notes.ts` |
| crates/yaml | Rust port of the parts of the `yaml` npm package (2.9.1) core uses: parseDocument, toJS, setIn and deleteIn, toString |

## mesa-core domains

| Domain | Holds |
| --- | --- |
| agents | The agents Mesa runs in a window or headless (Claude Code, Codex, Antigravity): their commands, screens, transcripts and config. |
| automations | Automations: rules, the scheduler under launchd, and each tick's actions. |
| cli | The command line as every command reads and answers it: argv parsed, the command table, refusals, routing and output. |
| decisions | Faro and the Decision model: decide, evaluate, place, status, the log, the guardrail and the keys. |
| doctor | `mesa doctor`, diagnostics and feedback. |
| git | Git as core runs it on a project's checkout: status, diffs, writes, stashes, sync and text. |
| files | A checkout's files as a person goes through them: folders with their git status, a file's kind, the Trash, copies in, and Finder. Reading and changing one file is in projects. |
| hooks | What an agent's hooks run (`mesa hook`), the hook files Mesa installs, and the event log they write. |
| impact | Impact: what sessions achieved, from their records and receipts. |
| logs | Logs: local servers' logs, and Cloud Logs through gcloud (queries, errors, incidents, asks, deploys, volume). |
| machines | Machines: Mesa on another computer over SSH, its list, its test and `mesa --machine` (ADR-0048), connecting one with a key of its own (own/, connect/, ADR-0055), making and deleting one at a cloud (cloud/, ADR-0058, ADR-0060), its setup, and the copy of its vault (ADR-0050). The move of this Mac to it (ADR-0051) is in profile/moves/machine. |
| notifications | The Inbox: its items, delivery and Doctor's findings. |
| phone | The phone: pairing, the sealed protocol, the mailbox, pushes and `mesa phone serve`'s answers. |
| pr_events | PR events forwarded into the sessions on their branches. |
| profile | The profile: its config, paths, keys, saved prompts, backups and the profiles beside it. |
| projects | Registered projects: the registry, clone, register, trust, overrides, files and checks. |
| prs | Pull requests on GitHub and Bitbucket: list, show, diff, drafts, reviews, merge and resolve. |
| receipts | Receipts: written for kept actions, listed and shown, each with its scope. |
| release | What this Mesa is and how it updates: about, what's new, versions, the update channel and installs. |
| reports | Child reports from workers to their parents: delivery, the ledger and replies. |
| search | `mesa search` and match-sorter's ranking. |
| serve | `mesa serve`, the Command server the app reaches the CLI through (ADR-0030, ADR-0032). |
| sessions | Sessions: their records, the board, starts and ends, input, native conversations, hosts, windows and runs. |
| shared | Helpers every domain shares: JSON, YAML, TOML and regexes as JavaScript reads them, processes, state files, locks, time, HTTP and the Keychain. |
| slack | The Slack app bots are asked from (ADR-0040): its manifest, tokens, settings and status, the listener that hears its mentions, the check of who may ask, each ask's way to the session its bot has for the thread, and the bot's answer in the thread. |
| skills | The skills library: list, sync, keep sections and landing a run's output. |
| sources | Connected sources (Atlassian, GitHub, Linear, ClickUp, Notion, the web): connections, trees, items and imports. |
| tasks | Task graphs and decision gates in `tasks.json`. |
| tickets | Tickets: the providers (Jira, GitHub, Linear, ClickUp), views, items and starts from a ticket. |
| usage | Usage: what sessions cost, pricing, rewind and the status line. |
| vault | The Obsidian vault: read, list, search, save, health, layout, links, its MCP server and the daily note. |
| worktrees | A project's worktrees: list, create, preview, apply and rerun. |

## Next

Nothing hands off to Node: every command in `mesa help` answers in Rust. What the binary still
declines answers as an unanswered command (mesa-core/src/cli/unanswered.rs).

## Front door notes

- mesa-core/src/profile/config.rs loads the profile config as zod does (shared/formats/schema.rs), from
  YAML read by shared/formats/yaml.rs: a file the two parsers could read apart, a key this Mesa does not know, or a part
  not read here yet (custom palette, worktree scripts and paths, grid groups, Cloud Logs) is declined.
  projects/ lists the registry the same way. `config` prints JSON only.
- mesa-core/src/shared/state.rs is core's JSON state files: `changeJson` under `<file>.lock`, atomic
  writes, the same text and modes. It never waits on a held lock or takes over a dead holder's:
  that, a file that does not validate, and every write a command does beyond the store's own
  settling read are declined.

- cli/route.rs sends each first word to the one module that owns it, after cli/prelude.rs (over
  `cli::dispatch::prelude`, the part of cli.ts's `dispatch` before a command runs).
- `--profile` takes a value in mesa-cli's `cli.rs`, so `--profile work <command>` routes by the command.
