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
| Release notes | packages/core/rust/release-notes | `whats-new`; `about` and `about licenses` (a development build's) | wired |
| Help | packages/cli/rust/cli-help | `--version`, the command list, an unknown command, every `--help`, argument and required-flag usage errors (rust/app/src/dispatch.rs), `mesa hook` outside a session, and `mesa help` itself with `--agent` (rust/app/src/help.rs) | wired |
| Profile paths | packages/core/rust/profile-paths | an unknown session id for show, archive, unarchive, goal, read, unread, diff, interrupt, `sessions <id> --children`, and every session command that reads the record first (send, answer, stop, rm, fork, handoff, swap, wake, merge, logs, panel, prompt, review, browser, image, files link, vault capture, `sessions config|controls|mode|model`), with their flag checks; a fresh profile's empty lists (rust/app/src/fresh.rs: prompts, queue list, grid, tickets views, logs asks, decisions log, ports, diagnostics, prs voice, vault status, automations list|tick, installs); the argument checks commands make first, in the CLI or first thing in core (rust/app/src/checks.rs: keys, models, sources, Jira keys, repos, workflow, report kinds, a session from the window); `profile`; tickets tracker|defaults of a project with no tickets.yaml; an unknown project for unregister, check, tickets follow|unfollow|tracker, import list|status|refresh, instructions list, worktrees rerun and logs sources|files|modules; `config --json`, `projects` sorted by name, a profile with no config, `receipts` / `receipts show` of a vault with no receipts yet (rust/app/src/fresh.rs), logs' project from the working folder, Cloud Logs with no `logs.gcp`; checks core makes as it opens the profile, a profile folder or a checkout: profile create/rename/remove, prs numbers and merge flags, projects update/discover, adopt, grid save/remove, gates create, check, logs add/remove/views import, files write/create/rename/delete/open (rust/app/src/opened.rs, checks.rs, files.rs); refusals that come before a command's first effect (rust/app/src/lookups.rs: browser clear, commands, logs, chat, review, reports reply, impact mark, projects visit, register, discover adopt, backup restore, vault save decision, instructions and skills read|write, run, type, import goal, automations add, vault read|search; start.rs: `open` and `worker` outside a window, up to the agent on PATH); gcloud missing for logs projects and views import-metrics (gcloud.rs); `sidebar tabs`; `obsidian vaults`; locked refusals under core's lock (locked.rs: automations approve|cancel|remove|enable|disable, queue remove); whole commands: `prompts save|remove` (prompts.rs), `update channel` (update.rs), `instructions list` (instructions.rs), `windows` (tmux.rs, through process.rs), `profile list` (profiles.rs), `worktrees list` without --sizes (worktrees.rs); parseArgs' unknown-option refusal (args.rs); with nothing in the keychain (keychain.rs, keyed.rs): `sources list`, `decisions key list`, `decisions use`, `phone status|unpair`, and the tickets reads of a source not connected; tickets views remove|rename and follow of an unknown view; whole commands of wave 13: `tasks create` and `gates create` (task_create.rs over task_file.rs), `statusline`, and `decide` and `decisions evaluate` refusals that read stdin and hand it on when they decline (piped.rs), `tickets <project>` with no tickets.yaml, `decisions place` with no model, `projects trust` with nothing waiting; wave 14: `log` and `daily` (daily.rs, local_time.rs reads the zone's TZif file); wave 15: the vault's receipts read as listReceipts does (receipts.rs), so `log` and `daily` answer in a vault that holds them, and `receipts` and `receipts show --json` (receipt_list.rs); wave 16: YAML written as the `yaml` package writes it (yaml_out.rs), so `config set` (config_set.rs, each value's style kept as core's Document keeps it), `logs star` (logs_star.rs) and `tickets unfollow` before tickets.yaml holds anything; receipts written as writeReceipt writes them (receipt_write.rs), so `vault save note` and `vault save decision` of a new note (vault_save.rs); `vault bases` (vault_bases.rs) and `logs views export` with no saved views (logs_views.rs); `vault init` of a laid-out vault (fresh.rs) and `impact mark` of an id no receipt has; `vault list` (vault_list.rs) and `vault open`'s refusals (obsidian.rs), over vault_scope.rs | wired |
| Format | packages/core/rust/format | `tasks` (list, show, an unknown id for retry and cancel), `gates` (list, an unknown or resolved gate for advise and resolve); `tasks.json` through rust/app/src/state.rs | wired |
| Git path | packages/core/rust/git-path | `git stage|unstage|commit`, `git branch create|checkout|delete` and `git stash create` of a project's root (git_write.rs: no receipt, the same git calls), `files tree`, `files read`, `files search` by name of a project's root (rust/app/src/files.rs; collate.rs orders names as ICU's localeCompare); `git status`, `git diff`, `git tracking`, `git branches`, `git stashes` and `git graph` (every branch) of a project's root, `git insight`'s unknown project, and `git stash apply|pop|drop`, `git discard`, `git push|pull`, `git message` and `git resolve` refusals (opened.rs) (rust/app/src/git.rs runs git as core does) | wired |
| Sessions board | packages/core/rust/profile-paths | `sessions` (list, --json, --all, --archived, --tree) and `search` with sessions over a board with records, tmux windows read and placed by Faro's rules (board.rs, board_look.rs, faro.rs, hook_signals.rs, screen.rs, search.rs, match_sorter.rs) | wired |
| Doctor and discover | packages/core/rust/profile-paths | `doctor` (every check, hooks compared with the original's own command, findings written to a new or merged inbox) and `discover` with nothing to find (doctor.rs, inbox_doctor.rs, discover.rs; self_words in original.rs) | wired |
| Usage, rewind, history | packages/core/rust/profile-paths | `usage`, `rewind`, `history` and `history search` over records and native Claude and Codex logs (usage.rs, usage_readers.rs, usage_pricing.rs, rewind.rs, native_history.rs) | wired |
| Impact, map, vault health | packages/core/rust/profile-paths | `impact`, `impact mark`, `map`, `vault health` (impact.rs, impact_mark.rs, impact_records.rs, decision_log.rs, map.rs, vault_health.rs, vault_links.rs) | wired |
| Hooks and scheduler | packages/core/rust/profile-paths | `hooks status|install|uninstall`, `automations status|install|uninstall` up to launchd (hooks.rs, hook_file.rs, codex_hooks.rs, codex_trust.rs, antigravity.rs, scheduler.rs) | wired |
| Inbox, child reports, guardrail | packages/core/rust/profile-paths | `notifications` (list, read, clear, delivery, deliver, delivered) and `reports` in a profile with no session records, `guardrail check` (inbox.rs, child_reports.rs, guardrail.rs) | wired |
| Backup, worktrees create, skills | packages/core/rust/profile-paths | `backup create`, `worktrees create` (no setup, carry, sparse or fetch), `skills list`, `skills sync` (backup.rs, worktree_create.rs, exclude.rs, skills.rs) | wired |
| Launch and git agent commands | packages/core/rust/profile-paths | `git compare`, `git graph --branch`, `git fix` (no hook), `git insight` (no records), `git pr-text` and `run` up to the agent, `open` and `worker` refusals through the agent check, `worker --task` of an unknown task, `adopt` of an id that is nowhere (hook_fix.rs, git_insight.rs, git_text.rs, skill_run.rs, start.rs, adopt.rs) | wired |
| Network | packages/core/rust/profile-paths | `prs setup`; `prs` and `pr-events` with nothing to read over the network; `pr-events --deliver` while off; `obsidian manager` (prs.rs, cli_state.rs, pr_events.rs, obsidian.rs) | wired |
| Shared readers | packages/core/rust/profile-paths | one owner each for wave 17: session records (records.rs over schema.rs), hook events (hook_events.rs), JS-exact JSON and numbers (js_json.rs), a TOML subset (toml.rs), hook files (hook_file.rs) | wired |
| Session starts | packages/core/rust/profile-paths | open and worker (agent checks, --after, --branch/--base, --terminal, --background, --with), worker --task, run (every path but the vault-landing skills), agents, history search, discover's full scan, adopt, fork, wake, swap, force-start, handoff --keep (start.rs, open_session.rs, launch.rs, agent_command.rs, skill_run.rs, run_end.rs, run_land.rs, guardrail_gate.rs, guardrail_patterns.rs, adopt.rs, fork.rs, wake.rs, swap.rs, force_start.rs, handoff.rs, task_start.rs) | wired |
| Hooks and live sessions | packages/core/rust/profile-paths | every `hook` path but Antigravity and a capture due, logs <session>, send (terminal and Structured, past a guardrail), prompt and answer (terminal and Structured), stop, sleep, archive, unarchive, interrupt, panel, awake, wait, rm, merge, stop --descendants, child reports, notifications and doctor with session records, pane-died receipts and run ends (hook*.rs, send.rs, answer.rs, stop.rs, panel.rs, wait.rs, remove.rs, merge.rs, structured.rs, report_ledger.rs, pane_died.rs, session_receipt.rs) | wired |
| Keychain, sources, tickets | packages/core/rust/profile-paths | sources list, connect, browse, disconnect; decisions key list|set|remove, decisions use; phone status|unpair; tickets for Jira, GitHub, Linear and ClickUp (views, preview, boards, filters, fields, repos, teams, show, assign, progress); import (keychain.rs, keyed.rs, connection.rs, http.rs over /usr/bin/curl, jira.rs, github_tickets.rs, tickets.rs, ticket_views.rs) | wired |
| Sources, tickets, import (all providers) | packages/core/rust/profile-paths, packages/core/rust/html-markdown | tickets (every subcommand, Jira, GitHub, Linear, ClickUp), import list/status/goal/refresh --no-notes (GitHub, Linear, ClickUp, Notion, Jira, Confluence), open --from checks, sources connect/browse, decisions key set, phone status/unpair with a pairing; zod issue lists (schema.rs), JS number literals (js_json.rs), Atlassian HTML to Markdown (html_markdown.rs over the html-markdown unit) | wired |
| Session wiring | packages/core/rust/profile-paths | open --from/--attach/--checkout, send to sleeping and background sessions, unarchive --resume, handoff without --keep, the queued session after a run | wired |
| Logs | packages/core/rust/profile-paths | logs ask, query, session, sources and request, gcp, errors, volume, counts, deploys, setup, views, local logs (logs_*.rs, gcp_config.rs, google.rs) | wired |
| Phone | packages/core/rust/profile-paths | phone beta, pair, push, push-test, serve (unpaired end); notifications deliver's push (qr.rs, phone_beta.rs, phone_pair.rs, phone_push.rs, phone_seal.rs, inbox.rs) | wired |
| Vault | packages/core/rust/profile-paths | vault read, list, search, context, goals, health, bases, status, init, open, mcp (--tools, a session's seven tools), save note|decision|summary, capture; the Stop hook's due capture and the landing run skills (vault_*.rs, capture_*.rs, landing.rs, run_land.rs, keep_sections.rs, obsidian.rs) | wired |
| Decisions | packages/core/rust/profile-paths | decide, decisions evaluate (relevance through vault search), status, log, place, mcp (decide.rs, systemone.rs, decision_*.rs, session_decisions.rs, mcp_server.rs, vault_binding.rs) | wired |
| Network git | packages/core/rust/profile-paths | git push|pull, message, pr-text, resolve (new session), prs (GitHub and Bitbucket), prs voice, prs merge (git_sync.rs, git_text.rs, recipes.rs, git_resolve.rs, pr_list.rs, pr_bitbucket.rs, pr_merge.rs, text_file.rs) | wired |
| Diff lines | packages/core/rust/diff-lines | (library: the rows of `git diff`) | gated, used by git.rs |
| Agent reference (`help`, `help --agent`) | | | open: `CommandReference` comes from @mesa/core, which the bridge cannot read |

## Next

What still falls back: writes with a receipt or a vault change (map, backup create,
vault saves and init, worktrees create, logs star, config set, tickets unfollow, skills sync,
hooks and automations install), a keychain that holds an item, the session list (sessions,
agents, history, rewind, search, reports), network (update check|revoked, prs, pr-events,
notifications), and deep reads (doctor, discover, impact, usage, hooks status, vault
list|health|bases|open, obsidian manager, git compare|fix|insight|pr-text, guardrail check, run,
adopt, worker --task, open --from).

## Front door notes

- rust/app/src/config.rs loads the profile config as zod does (schema.rs), from YAML read by
  yaml.rs: a file the two parsers could read apart, a key this Mesa does not know, or a part
  left to Node (custom palette, worktree scripts and paths, grid groups, Cloud Logs) falls back.
  projects.rs lists the registry the same way. `config` prints JSON only; its YAML is Node's.
- rust/app/src/state.rs is core's JSON state files: `changeJson` under `<file>.lock`, atomic
  writes, the same text and modes. It never waits on a held lock or takes over a dead holder's:
  that, a file that does not validate, and every write a command does beyond the store's own
  settling read go to the original.

- One unit owns each first word (`app wire` refuses a command another unit has). Every unit's
  glue starts with `dispatch::prelude`, the part of cli.ts's `dispatch` before a command runs.
- `--profile` takes a value in `cli.rs`, so `--profile work <command>` routes by the command.
