# ADR-0003: Session state comes from agent hooks first, agent listings second, tmux tail last

Status: accepted, amended 2026-12-15 (a coordinator answers its worker's prompt, #1349; Codex's rollout and pane over its last hook, #1469), 2027-01-02 (the person's words arrive as theirs)
Date: 2026-09-24

## Context

The proposal named Claude Code hooks (SessionStart, UserPromptSubmit, Notification, Stop) and Codex notify as the state signals, with the tmux tail as fallback. Research (docs/research/sources/claude-code.md and codex-cli.md) changed the picture:

- Claude Code 2.1.281 has 32 hook events. `PermissionRequest` fires when Claude waits on a permission prompt. `AskUserQuestion` has no dedicated event; it is a normal tool call visible through `PreToolUse` or `PermissionRequest` with matcher `AskUserQuestion`. `Stop` is turn end; `SessionEnd` is session end with a reason. Hooks can be async. Every payload carries `session_id`, `transcript_path`, `cwd`, and `hook_event_name`. No environment variable carries the session id.
- `claude agents --json` exists and lists live sessions with `pid`, `cwd`, `kind`, `startedAt`, `sessionId`, `name`, `status` (verified locally, status value `busy` observed).
- Codex 0.154.0 has a hooks system with `session_start`, `user_prompt_submit`, `pre_tool_use`, `post_tool_use`, `permission_request`, `stop`, and others, configured as `[[hooks.<event>]]` in config.toml. `notify` still works but is marked legacy in the source and fires only on turn completion, never on approvals. `codex agents` browses sessions on the local app-server daemon (inferred from command descriptions, to be verified in the spike).

## Decision

Three signal sources, in priority order, feeding Faro's state classifier:

1. **Hook events.** `mesa hooks install` writes idempotent entries into `~/.claude/settings.json` (SessionStart, UserPromptSubmit, PermissionRequest, PreToolUse with matcher AskUserQuestion, Notification, Stop, SessionEnd) and `~/.codex/config.toml` (session_start, user_prompt_submit, permission_request, stop, session_end where available, plus legacy notify as a fallback). Every hook runs `mesa hook <agent>`, which reads the JSON on stdin and appends one line to `~/.mesa/<profile>/sessions/events/<mesa-session-id>.jsonl`. Correlation uses the `MESA_SESSION_ID` and `MESA_PROFILE` variables set on the tmux window, which the agent process and its hook children inherit. When they are absent the hook exits 0 immediately.
2. **Agent listings.** `claude agents --json` and, if the spike confirms it, `codex agents`, plus the session files under `~/.claude/projects/<escaped-cwd>/` and `~/.codex/sessions/`. Used for liveness, for the agent session id when a hook was missed, and to show sessions not started by Mesa as read-only rows.
3. **tmux.** `pane_dead`, `pane_current_command`, `window_activity`, and the `capture-pane` tail, classified with pattern detectors in the style of CCManager's claude.ts and codex.ts (MIT). This is the only source for a session whose hooks are not installed.

Faro's rules backend maps these into one of `working`, `waiting-permission`, `waiting-question`, `idle`, `done`, `failed` with a confidence: a fresh hook event gives 0.95 or higher, an agent listing 0.85, a tail-only classification 0.6 to 0.8. The adapter backend is consulted only when the rules backend's confidence is below a profile-configured threshold.

## Evidence

docs/research/sources/claude-code.md, codex-cli.md, alternatives.md, all accessed 2026-09-24. `claude agents --json` run locally on 2026-09-24.

## Consequences

- The Notification hook is kept for idle detection but is no longer the permission signal.
- Codex hooks may require a trust step (`--dangerously-bypass-hook-trust` exists). The P0 spike records the exact behaviour and the event payloads for both agents.
- Transcript JSONL formats are documented as internal for Claude Code; Mesa reads only session ids and timestamps from them, never message content.

## Amendment 2026-09-24: tail is display, not truth

docs/research/sources/claude-agentic-os.md (11 setups surveyed) shows pane-text parsing is the least reliable signal and that tools reading `claude agents --json` (tmux-claude-hatch) and hooks (claude-activity-monitor) are the ones that hold up. Ordering stays hooks, then agent listings; the tmux tail is shown on the board as "last output" and used for state only when neither other source has spoken, with confidence capped at 0.6. Permission prompts are answered by the human inside the attached session, never relayed through Mesa.

## Amendment 2026-09-24: v1 is Claude Code only

The owner asked to ship Claude Code first and add Codex later. Every P2 issue implements the Claude path only; the Codex paths (hooks in config.toml, `codex` open and resume commands, `codex agents`, Codex tail patterns, `codex exec` for headless runs) are collected in one follow-up issue in P3. The signal design above is unchanged. The board's "open its terminal" action in v1 opens the session in the user's terminal app attached to the tmux window (`mesa attach`); the embedded xterm terminal is optional for the week-one target.

## Amendment 2026-09-24: observed Claude Code signals

docs/spikes/state-signals.md (issue #6: Claude Code 2.1.281 and 2.1.282, run live in a tmux window with temporary hooks) records the real payloads. Where they differ from the text above, the spike wins:

- The session id is in the environment. Every hook process has `CLAUDE_CODE_SESSION_ID` equal to the payload's `session_id`, next to `MESA_SESSION_ID`, `MESA_PROFILE`, and `TMUX_PANE` inherited from the tmux window. Correlation by `MESA_SESSION_ID` works as designed.
- `PermissionRequest` also fires for `AskUserQuestion`, 0.04 s after `PreToolUse`. `waiting-permission` is a PermissionRequest whose `tool_name` is not `AskUserQuestion`; `waiting-question` is PreToolUse with matcher AskUserQuestion, or a PermissionRequest for that tool.
- `mesa hooks install` also registers `PostToolUse`. None of the seven hooks above fires between an approval or an answer and `Stop`; PostToolUse does, so it marks the return to `working`.
- A user denial (Esc, or "No" on the prompt) fires no hook at all: PostToolUseFailure, PermissionDenied, Stop, and Notification stayed silent for 117 s. A waiting state from a hook therefore yields to a later `claude agents --json` poll that says `idle` or `busy`.
- `claude agents --json` reports `status` `idle`, `busy`, or `waiting`, and while waiting it adds `waitingFor` (`"permission prompt"` or `"input needed"`). The listing alone separates the two waiting states at 0.85. The row disappears on exit and on SIGKILL.
- Notification `permission_prompt` fires about 6 s into either kind of wait, with the same message, so it adds nothing over PermissionRequest. `idle_prompt` fires 60 s after Stop and not after a denied turn. Stop is the idle signal.
- SessionEnd (`reason: "prompt_input_exit"` after `/exit`) does not fire on SIGKILL. `failed` comes from tmux `pane_dead_signal` or a nonzero `pane_dead_status` with no SessionEnd, at 0.85: that is a process fact, not tail text, so the 0.6 tail cap does not apply. `StopFailure` (a turn ended by an API error) is the hook-level `failed` signal; it was not captured and stays unverified.

## Amendment 2026-09-25: agent listings on the board

Issue #23 wires the second signal into `mesa sessions`:

- Each call reads `claude agents --json` once, with a 2 s timeout. Any failure counts as an empty listing.
- A listed process belongs to the Mesa session whose tmux window it runs in (its pid is the pane pid, as the spike found). Failing that, it belongs to the newest open session that holds its agent session id. A `/clear` keeps the pane but not the id; a resumed conversation keeps the id but not the pane. A stopped session runs nowhere, so it never matches.
- A session the listing names is alive even without a window, so it is not marked `done` from tmux. Its listing status is shown as `agentStatus`. The record's state is left to Faro's rules (#25).
- Every other listed process is a foreign session, shown read-only. Its state comes from the listing alone, at 0.85. A wait the listing cannot name gets 0.6, and a status it has never shown gets 0.5.
- Sessions held by another profile's records are left out, so each profile's board shows only its own sessions. Mesa never acts on a foreign session.

## Amendment 2026-09-25: the rules, as built (#25)

`classifySession` in packages/core/src/sessions/signals/state.ts asks one Choice over the six states, one Score for attention, and one Noul ("a human is needed now") through `decide`. Its fixtures are in `sessions/signals/fixtures/state/`.

- A hook event more than a minute old gets 0.8, unless the listing agrees with it, in which case it gets 0.95. An idle Stop that names running background work also keeps 0.95 against a busy listing, since that work explains it (2026-11-13: at 0.8 a parent with a server running in the background never got its child reports).
- A hook event that means nothing for state is skipped in favour of the one before it: a `Notification` of type `permission_prompt`, or a `PreToolUse` for another tool.
- Tail patterns score 0.6. That is the cap from the "tail is display" amendment, and the low end of #25's 0.6 to 0.8.
- The tail is read only when neither a hook nor the listing speaks. It uses CCManager's Claude Code markers (ADR-0005, attributed in the file header), split into a permission wait and a question wait by the screen's own words.
- A waiting hook event yields to a listing that disagrees only once it is more than 2 s old. The listing trails the hook by about 0.3 s, and the spike saw it read `busy` just after a PermissionRequest.
- An idle hook does not yield to a listing that reads working while the `Stop` before it names running `background_tasks`: Claude's listing reads `busy` for as long as that work runs, and its notices start a turn with their own `UserPromptSubmit`. An `idle_prompt` after that `Stop` repeats it (#699).
- A session already `done` or `failed` stays that way when its window later vanishes.
- A state's start time is the hook event's time. For the listing and the tail, it is when the board first saw the state.
- A wait always outranks every other state on attention (CONTEXT.md, Attention score). The Score's spread between levels is its answer, not doubt, so it never sends a decision to the adapter; only Choice and Noul answers are checked against the threshold.

## Amendment 2026-09-25: the board reads every pane (#27)

The board shows each session's last output line, so every look captures each window's pane, including a dead pane, which keeps its last screen. For state, the tail is still the last resort: it is passed to the rules only for a live pane that no hook and no listing speaks for. That is one `capture-pane` per window per look, every 2 s in the app. This is cheap at a handful of sessions; batch the captures if boards grow.

## Amendment 2026-09-25: transcripts give context use, and /clear changes the agent session id (#70)

docs/spikes/context-use.md measured a session's context use from outside it, on Claude Code 2.1.283, against the status line at eleven points on 200k and 1M windows.

**Accuracy.** At rest, the largest difference was 0.48 points, the status line's own rounding. While a request is in flight, the transcript trails by that request (up to 11.7 points measured). Right after `/compact`, its last usage is stale until the next reply.

Three things change.

**Context use.** Mesa now reads more from transcripts than session ids and timestamps. From the last main-chain assistant message (not a sidechain, that is not a subagent's) it reads `message.model` and `message.usage`, with `type`, `isSidechain`, and `timestamp`. It also reads `compact_boundary` entries. It still never reads message content.
- That gives the record's `context: {used, window, at, source: 'transcript'}` (#75), with `used` in percent of `window`.
- The window is the model's native window, held to 200k when `CLAUDE_CODE_DISABLE_1M_CONTEXT` or a third-party provider is set. The transcript alone cannot tell those apart, since both report `claude-opus-5-5`. A model Mesa has not measured has no reading.
- The transcript format stays internal to Claude Code, as Consequences says, and Mesa now depends on the shape of these fields too.

**The agent session id is not fixed for a session's life.** The #23 amendment above already noted that `/clear` keeps the pane but not the id. The spike recorded the hooks:
- `/clear` fires `SessionEnd` with the old id and reason `clear`.
- It then fires `SessionStart` with the new id and source `clear`.
- `claude agents --json` reports the new id for the pane's pid.

**Following the new id (#92, done).** The record follows the listing and the `SessionStart`, and a `SessionEnd` with reason `clear` no longer ends the session. Before #92, two things went wrong:
- that `SessionEnd` read as `done`;
- the nested-claude guard dropped every later event.

#92 landed it: `recordHookEvent` moves the record to the id of a `SessionStart` with source `clear` and logs it (any other source under another id is still a nested claude's, and dropped); each look saves the id the listing names for the pane's pid; and `hookState` gives a `SessionEnd` with reason `clear` (or `resume`, whose agent also goes on) no state.

## Amendment 2026-09-26: tmux reports an agent's exit itself (#68)

The tmux signal was read on each look, so an agent that exited was noticed only at the next `mesa sessions`. Mesa's server now carries one global `pane-died` hook, only on the profile's own socket. `ensureServer` sets it on every start, and each look at a board with sessions sets it again (without starting a server), so a server an older mesa started gets it too. It runs `run-shell -b "<mesa> --profile <profile> hook tmux pane-died -- #{q:session_name} #{q:window_name}"`.
- **Quoting.** `-b` keeps one slow hook from holding up the next pane's. `#{q:...}` shell-quotes the names tmux fills in, and a `#` in Mesa's own path is doubled so tmux's formats leave it alone.
- **The state.** The handler records the exit at once: `done` for exit status 0, `failed` for another status or a signal. The confidence is the tmux signal's 0.85 (a process fact), the source is `tmux-hook`, and the record gets an `exited` event. A later look keeps that state.
- **Not a stop.** The owner decided the hook does not set `endedAt`, which means stopped. A crashed agent keeps `failed` attention and its last screen on the board, and `mesa stop` still removes its window and closes its receipt.
- **Which window.** tmux names the session last active, which is a terminal's `_view-` session when one is attached, so the handler matches the window by its name, which holds the Mesa id. Anything that is not a Mesa window of this profile is left alone, with exit 0.
- **Reporting.** `mesa hooks status` reports whether a server runs and whether it has exactly this mesa's hook. `mesa doctor` warns when the hook is missing (none is needed without a server) or when Claude Code's hooks are.

Evidence: tmux 3.7c, checked live. `show-hooks -g pane-died` prints `pane-died[0] <command>`, and `set-hook -g` replaces the hook's list, so starting again leaves one. A pane that dies runs the hook with its names filled in, within a second (packages/core/src/sessions/tmux/backend.test.ts), and a hostile window name reaches the shell as one word. Without `-b`, two hooks ran one after another. In the #68 reviews, the hook took about 115 ms warm, and an attached view named the pane's session.

## Amendment 2026-09-26: Codex runs interactively, embedded, read from rollouts and its screen (#158)

docs/spikes/codex.md (issue #43, codex-cli 0.154.0) recorded Codex's signals, and the owner decided the shape in #43's comments. This supersedes the "v1 is Claude Code only" amendment for interactive sessions: `mesa open --agent codex` starts Codex in a Mesa window, and stop, resume, send, and the board work for it. Its hooks come with #159 and its headless runs with #160; until then Codex has no hook state and no headless entry in `AGENTS`.

- **Embedded, off the daemon.** A plain `codex` attaches to a running app-server daemon, whose hooks then run with the daemon's environment (not the window's `MESA_SESSION_ID` and `TMUX_PANE`), and whose `/exit` only disconnects. Any `-c` override keeps the TUI embedded: Codex reuses the daemon only when the config is replayable. Every Mesa `codex` start and resume carries `-c mesa.embedded=true` (`CODEX_EMBEDDED` in agents.ts). The key is under Mesa's name, so it sets nothing Codex reads and overrides no setting of the user's; it is one constant, so the command line stays byte-stable. Checked live in #158 against a running daemon: no `← for agents` footer, `/exit` closed the pane, no warning for the unknown key, while a plain `codex` beside it attached. (Since 2026-12-15 the flag is `--no-daemon`, Codex's own for this: 0.177.4 refuses an unknown `-c` key, so `mesa.embedded` ended every Codex window at its start.) This rests on observed, undocumented behaviour, so `mesa doctor` warns (`codex daemon`) while `$CODEX_HOME/app-server-control/app-server-control.sock` exists, `CODEX_HOME` read from the environment Mesa runs with, else `~/.codex`.
- **The commands.** Start: `codex --no-daemon [-- <goal>]`, the goal after `--` so a goal that is a subcommand's name (`review`) stays a prompt. Resume: `codex --no-daemon resume <thread id> -C <recorded folder>`, run in that folder, so no directory picker stops it. Quit: `/exit`. Codex's paste detection can turn an Enter sent right after the text into a newline, so `send` and the quit wait 0.3 s (the entry's `submitDelayMs`) between the text and Enter; Claude's Enter still follows at once.
- **The agent session id.** Codex has no `--session-id`: it picks its thread id, and writes the thread's rollout at the first prompt. Until #159's SessionStart hook, each look at the board reads it for a Codex session that ran and has none: the newest interactive (`originator: codex-tui`) rollout under `$CODEX_HOME/sessions/<local YYYY/MM/DD>/` whose first line's `session_meta.payload.cwd` is the session's folder, that started after its window opened (and before its stop), and whose id no session holds. The day of the window's opening and the next are searched, for a start held past midnight. Sessions are matched newest window first, so two opened in one folder each get their own thread. A look fills it before the listing is matched, so a session's own thread is never a foreign row.
- **The listing.** `codex agents` is a TUI with no JSON, needs the standalone installer layout, and sees live state only for daemon-hosted sessions, so it is not the second signal. Codex's listing is its rollouts written in the last 10 minutes, from every date folder (a resumed thread keeps its original folder), by the injected clock, each with its thread id, folder, and start, and no pid or status. A rollout says nothing of what its session does now or whether its codex still runs, so a Codex listing row gives no state: a Mesa session it names is still read from its window and tail, and is not kept alive by it; a foreign one (`ext-<thread id>`, as it has no pid) is a guess at `working` at 0.5, as for a status a listing has never shown, until its rollout is 10 minutes old.
- **The screen.** Codex's tail patterns, at the tail's 0.6: the startup gates (folder trust, `Hooks need review`, and `Choose working directory to resume this session`) need a person, read as `waiting-question`; the approval dialog is `waiting-permission`; the working marker (`• Working (`, `esc to interrupt`) is checked before the composer's idle placeholder (`› Ask Codex to do anything`), which stays on screen while a turn runs. The last output line is the last `• ` line above the composer.
- **Not yet.** Codex sessions are not adopted, and their context use is not read.

Evidence: docs/spikes/codex.md, including its "Checked in #158" section; packages/core/src/agents/codex/ and its fixtures.

## Amendment 2026-09-27: Codex hooks (#159)

Mesa now installs seven Codex events in `$CODEX_HOME/hooks.json`, sharing Claude's JSON editing owner. Commands keep the same Mesa-window guard and silent tail, use `hook codex`, and have no timeout. Install is byte-stable when unchanged and uninstall leaves user hooks. Only Codex's TUI grants trust: Mesa reads each handler's `trusted_hash` under its actual file, event, group, and handler position in config.toml and never passes a hook-trust bypass. This records the presence of Codex's trust decision; Mesa does not reproduce Codex's internal hash recipe.

Codex's first SessionStart claims the window's record. Later events find the active record by payload `session_id`, while still requiring the calling environment to name a recorded Mesa Codex window. Unknown nested ids are dropped. A prompt-less SessionEnd logs `done` without claiming an id. The matched record id also reaches queue and receipt effects. Codex's Interrupt is `idle`, and SessionEnd is `done` regardless of reason; the other mappings and 0.95 confidence follow docs/spikes/codex.md. Claude's existing log-only fallback and `/clear` behavior stay intact.

Trust is TOML, including comments and multiline strings, so the reader uses smol-toml instead of matching text. Invalid config fails closed without echoing parser excerpts that might hold keys. The existing Doctor screen and CLI show installation and each event's recorded trust. Evidence: Codex hook fixtures and tests, CLI/Doctor tests, and the live check in docs/spikes/codex.md.

## Amendment 2026-10-03: rules only (ADR-0020)

ADR-0020 removed the adapter backend. The rules' reading is the session's state, sure or not, and no model is asked below the threshold. The signal order and confidences above are unchanged.

## Amendment 2026-11-10: async hooks, events ordered by `at` (#894)

Claude Code runs the hooks whose output Mesa never returns (PostToolUse, Notification, SubagentStart, SubagentStop) with `async: true`, so the agent no longer waits about 0.13 s of Node on each. Their lines can land after a later event's, so a line's `at` is when its hook process started, and `readHookEvents` returns events ordered by `at` rather than file order. PermissionRequest, which blocks on a person anyway, and SessionEnd, which must finish before Claude exits, stay synchronous with SessionStart, UserPromptSubmit, PreToolUse and Stop.

## Amendment 2026-11-10: the listing only when hooks cannot settle it (#896)

A look runs Claude Code's listing only when some live Claude session has no running window, or its latest hook is older than `FRESH_MS` (60 s) or is a wait, which a denial ends with no hook. Otherwise the last listing, kept in `sessions/listing.json` and reused while under `FRESH_MS` old, gives foreign rows, pids and names, so a /rename or a foreign session can show up to a minute late. A board with no live Claude session always lists, as foreign rows have no other signal. Codex's listing reads files and always runs. Which listing is costly is the agent's (`AGENTS[agent].listing.costly`). States and confidences are unchanged.

## Amendment 2026-11-12: a person answers a prompt through Mesa (#1070)

The 2026-09-24 line "never relayed through Mesa" now reads: never relayed by an agent. Epic #902 asked that a person answer a session's prompts away from the pane (ADR-0027), so `mesa answer`, the desktop's prompt card and, later, the phone answer a Pending prompt (CONTEXT.md) for a person. An agent caller, any process inside a Mesa window, is still refused, as `mesa send` refuses to type into a wait. Mesa answers only prompts an agent's reader qualified live (docs/spikes/prompt-answers.md): Claude Code's permission dialog and a single-choice AskUserQuestion, and Codex's command and edit approvals. It offers Allow and Deny, never a choice that changes permissions for later. The prompt is read from its hook event and the pane's tail, and an answer is checked against the prompt still on screen, so one given for a prompt already answered in the pane is refused as stale. Each answer leaves an `answer` receipt naming where it came from.

## Amendment 2026-11-14: hooks in Structured view (#1186, ADR-0029)

The hooks fire in `mesa host`'s stream-json mode (SessionStart, UserPromptSubmit, PreToolUse, Stop and SessionEnd measured; PermissionRequest and Notification not yet), with the window's `MESA_SESSION_ID`, so the first signal source is unchanged. The host's own turn start and end are a second signal; the tmux tail is not read for a Structured session.

## Amendment 2026-12-15: a coordinator may deny, and by opt-in allow, its own worker's prompt (#1349)

"Never relayed by an agent" (2026-11-12) has one exception, decided by the owner on 2026-12-12 in epic #1346, after orca's orchestration (https://orca.dev/docs/cli/orchestration): a crew stalled overnight on one worker's permission prompt that only a person could answer.

- **Deny, always.** A worker's parent now (`parentNow`, so a resumed or handed-off coordinator still counts) may deny that worker's permission prompt with a reason: `mesa reports deny <worker> --prompt <id> --reason "<what to do instead>"`. A pane's prompt is denied as a person's Deny (Escape), then the reason is typed as the worker's next message, past the waiting state the record still shows, since a denial fires no hook; a Structured session's deny carries the reason to the agent. Any other caller, a person included, is refused: a person uses `mesa answer`.
- **Allow, opt-in.** With `sessions.coordinatorAllows` on (Settings > Sessions, default off), the parent may allow the prompt once with a reason: `mesa reports allow`. It answers `allow`, never "always allow", and never a question, plan approval or folder trust. The command or path the prompt names passes the guardrail first, as a sent prompt does: `block` refuses the allow whatever the setting, and `ask` leaves it for the person. A project's mesa.yaml `coordinatorAllows: false` wins over the profile. Only the direct parent, one level up: a grandparent is refused.
- **The person keeps the prompt.** The desktop and the phone still show it with Allow and Deny, and the first answer wins: a later one, the coordinator's or the person's, is stale by the prompt id, as before. The `answer` receipt names the coordinator (`by`), the reason, the tool and, for an allow, the guardrail's verdict with its Decision; the worker's record keeps `coordinatorAnswer`, which its crew card shows, and an allow leaves a read notice in the Inbox for the person to review.
- **The waiting report names the prompt.** A `waiting` Child report carries the tool, its command or path, and, for a Claude Code pane, the prompt id (`claude_permission_id`, the id `mesa prompt` gives, worked out from the hook event alone), so the coordinator can decide without attaching.

Evidence: unit tests in `reports/coordinator.rs` (parent, stranger, setting off, project override, guardrail block and ask) and `reports/prompt.rs` (the waiting line), the app cases in `app_reports.rs`, and the live check on a throwaway profile recorded in #1349's pull request.

## Amendment 2026-12-15: a Codex session's rollout ends its turn, its pane ends a wait (#1469)

A Codex state came from its last hook alone, so it held until the next one. Run live on codex-cli 0.177.4 in a throwaway profile, with hooks, pane and `mesa sessions` sampled about once a second:

| Case | Hooks, in order | Pane | Mesa read before |
| --- | --- | --- | --- |
| plain turn | UserPromptSubmit, Stop | `• Working (`, then the composer | `working`, `idle`: right |
| prompt allowed, a 15 s command | PermissionRequest, then nothing for 16 s, PostToolUse, Stop | the dialog, then `• Working (` | `waiting-permission` for the whole command |
| prompt denied (Esc) | PermissionRequest, Interrupt | `■ Conversation interrupted` | `idle`: right |
| turn interrupted (Esc), while it wrote and while a command ran | UserPromptSubmit, Interrupt | the same | `idle`: right |
| `trust` mode (`--approve-for-me`) | PermissionRequest, PostToolUse, Stop | `• Reviewing approval request (`, then `• Working (`, never a dialog | `waiting-permission` through the review and the command |
| a turn that ends in an error (a model the account lacks) | UserPromptSubmit, then nothing | `■ The '...' model is not supported`, the composer | `working` for good |

So no hook fires at an approval or at a turn's error, and PermissionRequest fires when Codex's own review answers. The rollout has both: every turn has `task_started` and then `task_complete` (an error's too) or `turn_aborted`, each with the `turn_id` the hooks carry, 0.1 to 0.3 s after the Stop or Interrupt, and `turn_context.approvals_reviewer` is `user` or `auto_review`. It has nothing at an approval, so only the pane says a dialog closed.

What wins now, for a Codex session in its terminal (`sessions/board/codex.rs`):

- **The rollout ends a turn.** A hook of a turn the rollout says is over, or one older than that end, yields to `idle` (0.85, source `listing`), however late the hook came. A turn newer than an idle hook is `working`; the hook's own turn still going 2 s after its Stop is too.
- **The pane ends a wait.** While the turn goes on, a PermissionRequest is `waiting-permission` until the pane shows the working marker or the composer, whose place the dialog takes: then `working` (0.6, source `tmux`). A dialog on screen that no hook told of is `waiting-permission` at 0.6. A pane Mesa cannot read leaves the wait as it is, so a real one never looks over.
- **Codex's own review asks nobody.** `mesa hook` reads the reviewer from the rollout and marks such a PermissionRequest `selfReviewed`: it means `working`, and raises no notice and no `waiting` Child report.
- **With no rollout to read**, the pane speaks once the hook is 2 s old.

This amends "tail is display" for Codex only: the pane settles a wait, at the tail's confidence. Codex's dialog is now read only at the pane's end, since an answer may quote one, and its new folder trust screen (`Trust this folder?`) is `waiting-question`. `mesa wait` also ends on the rollout's end. Claude Code's states are unchanged, and a Structured Codex session's are not touched.

Evidence: the live run above, repeated after the fix with each case right, and `rust/mesa-cli/tests/app_sessions_codex.rs`, whose cases have its hooks, rollout lines and panes with invented content.

## Amendment 2026-12-22: child news is no hook problem, and waits behind a question

Since #888 a parent's `Stop` hook answered `{"decision":"block","reason":<news>}` to go on with its Child reports. Claude Code shows each as a yellow "Stop hook reported a problem", so the owner read an error after almost every coordinator turn, some right under a question the coordinator had just asked. Run live on Claude Code 2.1.355, the same hook and the same words:

| Stop answer | The person sees | The agent |
| --- | --- | --- |
| `decision: block` with `reason` | "Stop hook reported a problem" and the news | goes on with it |
| `hookSpecificOutput.additionalContext` (Claude Code 2.1.163) | "Stop hook says: " and the news | goes on with it; the next `Stop` has `stop_hook_active` true |

The other ways, from its hook documentation: `systemMessage` reaches the person and not the agent, `continue: false` ends the turn, `UserPromptSubmit` context waits for a prompt, and `asyncRewake` wakes an idle agent but needs a process kept waiting per session.

- **Claude Code gets news as `additionalContext`.** Its limit is 10,000 characters, past which the agent gets a file's path, so a `Stop` claims the reports that fit, the ones that woke the parent first, and the rest stay pending.
- **Codex's turn ends, and its news is typed.** Its `Stop` schema has no context field (codex-rs `stop.command.output.schema.json`), and its TUI's source (`hook_cell.rs`) shows a `block` as a red "Blocked by hook"; neither was run live. So its `Stop` claims nothing, and `mesa reports --deliver` types the news as a turn of its own once it is idle. The cost: like any news to an idle parent, it needs the app open.
- **An idle parent is woken as before**, by `mesa reports --deliver`.
- **A question to the person stays the last thing said.** A `Stop` whose reply ends on a question, with its options or one closing line after it at most, is marked `asksPerson`, as the payload kept is cut to 200 characters. Its news waits for the end of the turn the person's answer starts. After 15 minutes with no answer it is typed as a turn of its own, ending with a line that has the parent ask again, so a worker is not held up all night.

The fence and the words around a child's text are unchanged. Evidence: the live run above and `rust/mesa-cli/tests/app_reports.rs` (`parent_news`).

## Amendment 2026-12-26: agent messages stay outside the Terminal composer

An idle placement says nothing about a person's unfinished input. A pane check races the next key, and a delayed Enter still submits whatever the composer holds. The owner reported both stranded messages and unintended submission of a private draft.

- Chat keeps the host socket (ADR-0029 and ADR-0045). Terminal sends use a private, locked queue. No fallback sends keys, reads the pane or opens a second process on the conversation.
- Claude Code and Codex return context at UserPromptSubmit and PostToolUse. Update hooks for these events. PostToolUse runs synchronously so stdout reaches the agent. Antigravity takes context on PreInvocation. A speaking Stop can also continue with messages and due Child reports. A Terminal Codex continuation can show "Blocked by hook".
- Without a native queue or a safe callback, messages wait for the next turn or explicit handling with mesa queue list and remove. Child reports stay in their ledger for the parent or its successor. The same callbacks can carry pending child news mid-turn. A failed stdout write leaves the batch pending. Before writing, Mesa marks the exact batch uncertain under its existing lock. A crash leaves those items visible for manual inspection in the queue and excludes them from automated delivery. The model provides no acknowledgement.
- The CLI cases named terminal_delivery in app_send.rs and app_reports.rs use fake windows that refuse pane access, with invented events for each agent.

Hook formats follow the [Codex](https://developers.openai.com/codex/hooks/), [Claude Code](https://code.claude.com/docs/en/hooks) and [Antigravity](https://antigravity.google/docs/hooks/) references.


An isolated Codex CLI 0.180.0 process running with --no-daemon accepted a second turn through `codex queue --thread <uuid> --message=<text>`. The loopback Responses stub saw the second marker once. Both turns completed in the same rollout. No key, input read or --resume was involved. For an idle live Codex Terminal Mesa checks the native queue capability, uses the saved UUID only, and verifies the acknowledgement names that thread. Unsupported clients stay on hook delivery. A native acknowledgement confirms queue acceptance only. An ambiguous attempt stays visible without automatic retry.

Existing synchronous UserPromptSubmit registrations that forward stdout can still take context. Old silent or asynchronous hooks cannot. Updating those hooks remains a user action and Mesa never grants Codex trust.

## Amendment 2026-12-28: idle Claude Code Terminal delivery

Claude Code 2.1.358 started a turn on a [FileChanged command hook with asyncRewake](https://code.claude.com/docs/en/hooks#filechanged) that returned the queued text and exited 2. In an isolated profile with a loopback provider, two sends reached the same conversation once each. A worker received distinct follow-ups while idle, after a simulated sleep and real wake, and after stop and resume.

Mesa adds these hooks to the foreground Terminal launch settings. SessionStart registers a private per-session watch path and checks for a send during startup. After enqueue, Mesa changes only the signal file. The callback checks the live window record and native conversation before taking the same locked batch as the ordinary turn hooks. Older launches keep their turn hooks. A successful write establishes handoff, with no model acknowledgement. The sender can track its pending message IDs without access to the recipient's message bodies or cancellation rights.

## Amendment 2026-12-29: idle Terminal parents and child reports

A nested Codex startup can leave a SessionIdentityAmbiguous event on the original parent. For child reports only, the latest main-agent hook after that marker must be a Stop matching a UserPromptSubmit from the same Mesa session, Codex thread and nonempty turn. A Stop and StopContinued pair can precede the final Stop in that turn. A clear (SessionIdentityChanged) still rules out the queue. Explicit sends retain both vetoes.

Claude Code's existing foreground wake hook can also take due child reports. The delivery pass signals the file and reports waiting. Only a matching callback can claim the news, after queued messages have priority and the callback rechecks idle confidence and unanswered questions. No watcher means the news stays pending. Antigravity 1.6.5 lists no equivalent queue in agy --help. Its Terminal uses [PreInvocation or Stop](https://antigravity.google/docs/hooks/). No provider needs a pane read or keystroke.

Evidence in app_reports.rs exercises all three child agents with each parent through isolated Terminal hooks, a fake native queue and Structured host sockets. A handoff alone cannot establish that a model processed the report.

## Amendment 2026-12-30: idle Terminals that stopped taking messages

Two kinds of idle Terminal kept every message queued.

- **Claude Code drops the watch when a command changes folder**, even one it resets ("Shell cwd was reset"). In Claude Code 2.1.358 with a throwaway home and a loopback provider, a wake worked before one such command and two later ones ran no hook. With a CwdChanged hook that returns the same watchPaths, both ran. Mesa now installs that hook beside SessionStart. A Terminal opened before this needs a restart or resume.
- **A Codex session marked SessionIdentityAmbiguous refused explicit sends forever.** They now follow the rule child reports have: a whole turn of the recorded thread since the marker confirms it. A SessionStart from compaction inside that turn does not break it. SessionIdentityChanged still rules out the queue. This replaces "Explicit sends retain both vetoes" above.

A reply from the phone waits up to three seconds for the Claude hook to take it and then reads as sent. A message the person cancels in that time stays reported as queued. A person's words that a wake hook handed over show in the chat as said, where Claude Code keeps them as a hook error.

Claude Code itself frames those words to the model as a system notification that is not the user's approval. An instruction sent this way starts a turn, but an approval may be asked for again.

## Amendment 2027-01-02: the person's words arrive as the person's

The owner answered "shall I go on?" from the phone and Claude refused, as the answer came through the wake hook. Reproduced with Claude Code 2.1.358 and Haiku on a throwaway profile. Idle and mid-turn alike, the model got `Stop hook blocking error from command "FileChanged": yes, go on` inside a task notification, and said it was not the user's approval.

**Decision.** Mesa starts a foreground Claude Code Terminal (2.1.358 or later) with a small mod of its own, `rust/mesa-core/templates/claude-mod`, written to the profile's `claude-mod` folder and given with `--plugin-dir`. Its timer looks at the session's signal file, takes the person's oldest words from the queue and submits them with `$.prompt.submit({ text, asUser: true, wait: false })`, documented as the person's own words, read bare. The same runs then did the work, with the draft still in the box.

- **Nothing is typed.** The draft is never read, moved or submitted, so a person typing at the Mac is not disturbed. Orca reads the draft off the screen, clears the box, pastes and submits: that can race the person, so it was not chosen.
- **Once.** The words are marked in the queue, under its lock, before the mod has them, and removed when Claude Code says they are in a turn. A crash between the two leaves them marked uncertain and never sends them again.
- **Fallback.** The hooks leave fresh words to the mod for three seconds. What it did not take, and what Claude Code refused, goes the old way. Words Claude Code has cannot be taken back, and keep an idle session awake. The record's `send` event then says `labelled`, and the phone says Claude has the message marked as not from the person. Claude Code refuses text that starts with `/`, and any text after the person pressed Esc until they type there again. Mesa does not work around either.
- **Dialogs.** With a question or permission dialog open the mod still has the words, and Claude Code keeps them behind it: they answer nothing.
- **Limits of the mod.** On a Team plan Claude Code keeps personal mods out of the settings hooks' own events, so the mod hooks only `session.start`. Claude Code's transcript and screen still name the mod. Its documentation says a text that enters a running turn "speaks for no person" to its own checks: in one run auto mode still asked before a write that the person had approved mid-turn. The phone holds a reply to a working session until the turn ends, where the same approval passed.

**Whose words.** Only the commands a person writes text with, and only when a person started the call (`profile/person.rs`): no agent variable is set, and no process above the call is an agent, Mesa's tmux server, or a Mesa command that ran a shell. A call through the Command socket is judged by the process at its other end. On a machine, the Mac that reached it says whether a person ran the call; an older Mesa does not say, so its words are labelled. When it cannot be told, the words are not the person's. Another session, a bot, a report, news, an automation, a pull request notice and review notes stay labelled. So does a bot group's turn, which carries other bots' messages beside the person's.

This is no wall against a hostile process of the same user. One that an agent detached to launchd, ran in another tmux server, or started over ssh looks like a person's, and any process of this user can write the queue file or press keys in the Terminal.

**Other agents.** Reproduced with Codex 0.180.0 (GPT-5.6 Luna) and Antigravity CLI 1.6.7 (Gemini Helium) on a throwaway profile, asking "shall I go on?" and sending "yes, go on". Hook context did not count: Antigravity was told the words were "not actually sent by the user", did nothing, and said it had not acted on them.

| Session | How the person's words arrive | While it works | Idle |
| --- | --- | --- | --- |
| Claude Code Terminal | Mesa's mod, `asUser` | In the turn; the phone waits for its end | Starts a turn |
| Codex Terminal | `codex queue`, the agent's own | Codex keeps them, then starts a turn with them | Starts a turn |
| Antigravity Terminal | its hook's `userMessage` step | Before the next model call, or right after the turn would end | Wait for the next typed turn |
| Chat of any of them | the host's prompt | The host's queue | Starts a turn |

- **Codex.** Mesa now uses the native queue for a person's words at work and behind a dialog too, not only when idle. The draft stays, a dialog stays open, and `/status` or `!touch` arrives as text. After Esc Codex keeps its queue until someone types a turn there. Mesa sees the `Interrupt` event last and says so (`waiting: typed-turn`). That queue outlives a quit and a resume, so sleep loses none of it. A Codex without that command, or whose thread is not certain, gets the words from the hook as before, `labelled`.
- **Antigravity.** `PreInvocation` may answer with `userMessage`, documented in the CLI's own hook guide. The transcript then holds a `USER_INPUT`, and the screen shows it as the person's. What Mesa itself says stays a separate system step. A `Stop` can only continue with a system message, so Mesa says that the person sent a message, and gives the words at the `PreInvocation` that follows. The phone no longer holds a reply for a working Antigravity Terminal, because no hook runs once it is idle.
- **Idle Antigravity is not solved.** Nothing Mesa may use starts its turn. The documented call, `agentapi send-message --as-user`, is for a sidecar that the person reviews and turns on. Mesa neither types there nor borrows a sidecar's environment: the words wait, the phone says so, and they count as the person's in the next turn.
- **Everyone else.** An agent, a bot, a report and news still go through the hooks as context. A follow-up does too, as its text and its task are Mesa's.

This replaces the last paragraph of the 2026-12-30 amendment, and its three seconds for the phone are now five.
