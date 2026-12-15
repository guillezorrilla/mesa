# Spike: what a crew costs its coordinator in tokens

Date: 2026-12-15. Issue: #1347, part of epic #1346. Measured on the owner's `default` profile from report-delivery receipts and three coordinator transcripts, and on a throwaway profile (`crewspike`) with invented tasks. Only aggregate numbers are written here; crews are numbered, not named.

Tokens are characters divided by 3, rounded. On the live run's skill load, Claude Code's own usage grew 12,255 tokens for 35,000 characters of skill and MCP text, 2.9 characters a token; mixed JSON and prose sits near that. Context and cache-read numbers come from the agents' own usage records and are exact.

## Result

A wake costs its coordinator its whole context, read again by the model requests in the wake (2 to 2.4 times the context, below); what the commands print is a small share of it. On a 34-wake crew the median wake re-read 696k tokens and added 2.4k. So the levers are, in order:

1. **Fewer wakes.** 16% of all report deliveries woke a coordinator only to say a worker had ended; in 28 of those 39 every ended worker had already reported (#1445).
2. **The few large reads.** `mesa help --agent` (37,000 tokens) and `mesa tasks --json` on a real profile (12,800) are read once or twice but stay in context for every later call (#1446, #1447).
3. **Per-step receipts.** Each is small, but each token is re-read by every later call; `mesa worker --json` is the one worth shortening (#1448).

## Step 1: what the receipts already hold

Each report delivery writes a decision receipt: `Gave N child reports to session <id> as its turn ended` (Stop hook) or `Typed N child reports into session <id>` (an idle parent), with the prompt's `chars` and the parent's `contextTokens`. `mesa receipts --kind decision --limit 5000 --json` gave 245 deliveries to 30 parents between 2026-11-13 and 2026-12-14: 196 typed into an idle parent, 49 at a turn's end. 223 carry `contextTokens`; together they are 70.1M tokens of context that a wake had to read at least once.

| Crew | Wakes | Reports | Context at a wake (tokens) |
| --- | --- | --- | --- |
| 1 | 70 | 81 | 114k to 465k |
| 2 | 44 | 44 | 172k to 694k |
| 3 | 33 | 37 | 86k to 351k |
| 4 | 29 | 30 | 146k to 795k |
| 5 | 11 | 11 | 61k to 105k |
| 6 | 10 | 10 | 490k to 669k |
| 24 others | 1 to 5 each | 60 | 63k to 478k |

The receipt gives one context size per wake, not the model requests inside it. The transcripts do ("requests" are the agent's API requests, each its own usage record; crew 3's receipts count 33 of its 34 transcript wakes):

| Coordinator | Wakes | Context at a wake's start (median) | Requests per wake (median) | Tokens read per wake (median) | New tokens per wake (median) |
| --- | --- | --- | --- | --- | --- |
| Crew 3 (Claude Code, shell calls) | 34 | 286k | 3 (mean 3.6) | 696k | 2.4k |
| A coordinator on this repo, 2026-12-15 (REPL calls) | 4 | 100k | 5 | 199k | 2.4k |
| Throwaway run below | 2 | 51k | 7 | 102k | 1.5k |

Tokens read per wake divided by the context at its start is 2.4 for crew 3, 2.0 for the other two: the first request of a wake writes the new text to the cache, and the later ones read it. The news prompt itself, over all 245 deliveries: median 674 characters (225 tokens), 90th percentile 1,023 (340), largest 2,378 (790).

**Wakes that carried nothing to do.** 39 of the 245 deliveries (16%) held only `ended` news. Of their 55 items, 34 came after that worker's own report (`done`, `failed` or its last reply) had already been delivered, and in 28 of the 39 wakes every ended worker had reported before; many follow the coordinator's own `mesa stop` or `mesa rm` when the work is over (the receipts do not say who stopped a worker, so that share is not counted). `ended` is not a quiet kind (`rust/mesa-core/src/reports/delivery.rs`: only `waiting` and a briefed `finished` ride along), so each wakes the parent alone. The median such wake re-read 243k tokens; the 29 with a context size re-read at least 9.3M, about 22M at crew 3's 2.4 reads a wake. For the 28 wakes #1445 would quiet, the 22 with a context size come to 8.3M, about 20M at 2.4. That is an upper bound on the saving: a quiet report still rides beside the next wake, adding its few lines there.

## Step 2: one coordinator, three workers, on a throwaway profile

Profile `crewspike`, its own tmux server and a scratch vault; project `lantern-cove`, a three-file git repo with an invented tide table. The coordinator (Claude Code, Opus) got one goal: plan three tasks in a graph (lows, highs, then a summary depending on both), start the ready ones as Haiku workers, merge each done worker, start what became ready, and stop. It did so in three turns; all three tasks succeeded and merged. A throwaway profile has no app or scheduler to deliver reports to an idle parent, so `mesa reports --deliver` was run by hand every 20 seconds, the job the app does.

The coordinator filtered most outputs in its own scripts, so each step's raw output was then measured by running the same command on the same profile, from inside the coordinator's session (`MESA_SESSION_ID` set, so the agent views apply), with a second graph of three tasks and two more workers.

| Step | Command | Characters | Tokens |
| --- | --- | --- | --- |
| The mesa skill | loaded once | 14,241 | 4,750 |
| of which the crew section | | 5,716 | 1,900 |
| Plan a task | `mesa tasks create ... --json` | 196 | 65 |
| | text form | 16 | 5 |
| See the graph | `mesa tasks --graph tides --json` (3 tasks) | 556 | 185 |
| What is ready | `mesa tasks --graph tides --ready --json` | 379 | 125 |
| Every graph | `mesa tasks --json` (6 tasks) | 1,560 | 520 |
| Start a worker | `mesa worker lantern-cove --task <id> --json` | 1,660 | 555 |
| | text form | 30 | 10 |
| Child report, 2 workers done | the news prompt, typed into the idle coordinator | 1,025 | 340 |
| Child report, 1 worker done | the news prompt | 618 | 205 |
| Pending reports | `mesa reports --json` (2 reports) | 887 | 295 |
| | text form | 270 | 90 |
| Merge | `mesa merge <worker> --json` | 366 | 120 |
| | text form | 114 | 40 |
| Its workers | `mesa sessions <id> --children --json` (5, one-line reports) | 2,558 | 850 |
| One worker | `mesa show <id> --json` | 2,036 | 680 |

The coordinator's turns, from its usage records:

| Turn | Requests | Tokens read | New tokens | Context at the end |
| --- | --- | --- | --- | --- |
| Start: skill, plan, two workers | 14 | 180k | 38.7k | 49.9k |
| Wake 1: two done reports, two merges, start the third | 8 | 101k | 1.8k | 51.9k |
| Wake 2: one done report, one merge, done | 6 | 104k | 1.1k | 53.1k |

What every output of the run added to the context, about 1.5k tokens a wake, is under 2% of what the wake read.

## Step 3: the five largest outputs a coordinator reads

From the real profile, inside the coordinator's window unless noted.

| Output | Characters | Tokens | What could go | orca's short view for the same step (read from its source; orca was not run, so its sizes are not measured) |
| --- | --- | --- | --- | --- |
| `mesa help --agent` | 111,118 | 37,000 | All but the command it was opened for. Both coordinators whose transcripts were read went to it to find one command and had to filter it (grep, or slicing it in a script) to keep it out of context; the SessionStart pointer names it whole. An index of the 327 command names is 5,778 characters (1,900 tokens); #1446 caps its index at 8,000 (2,700). #1446 | The guide has a reference table; `skills get orchestration --reference <file>` loads one, 423 to 10,070 characters (`src/cli/skills/guides/orchestration/references/`). |
| `mesa tasks --json` | 38,342 | 12,800 | 48 of its 53 tasks are settled or another coordinator's, and each carries its whole spec (533 characters on average). The five open ones, one line each, are 545 characters. #1447 | `task-list --ready --brief` (`references/coordinator-loop.md`). |
| `mesa sessions --json` | 11,079 (50 rows) | 3,700 | Already the agent view; outside a window it is 24,487. A coordinator wants `--children`, which the skill already names. Not filed. | `worker-list`, scoped to the Run. |
| The mesa skill | 14,241 | 4,750 | Read once per task. orca's stub and guide are 15,572 characters together, so Mesa's is no larger. Not filed. | `skills get orchestration`, once, references on demand. |
| `mesa sessions <id> --children --json` | 4,225 (5 workers, real reports) | 1,400 | Each row repeats the worker's whole report, which the news already carried. About 280 tokens a worker; read a few times a crew. Not filed. | `worker-list` rows: dispatch, state, `next`. |

Smaller, but read on every start: `mesa worker --json`, 1,660 characters (555 tokens), repeats the goal the coordinator wrote, the worker brief, tmux names and decision fields. orca's `worker-start` prints `dispatchId`, `taskId`, `state`, `agent`, `model`, `workspace` and `next` last, as `name=value` text or JSON, with `--full` for the long form (`src/cli/orchestration/agent-view.ts`, `workers/worker-start-agent-view.ts`). The text form is already 30 characters; #1448 caps the JSON at 400 (about 133 tokens), saving about 420 tokens a start. Every token in context is read again by each later request: crew 3 made 233 requests over its whole session (its start and the person's turns as well as its 34 wakes), so 420 tokens read at its start were re-read about 230 times, about 95k tokens. #1448

The rest are already short: `mesa tasks create` (65), `mesa merge` (120; orca has no merge), `mesa reports` (295 for two reports). The news prompt (median 225 tokens) matches orca's: a chat gets each message whole, and a terminal gets a pointer and runs `check`; its fixed header and footer are about 120 tokens. What costs is not its size but the wakes it causes that need nothing (#1445).

## Follow-up issues

| Issue | Output | Saving measured |
| --- | --- | --- |
| #1445 | `ended` news after a worker's own report, or after its parent stopped it, rides along | 28 of 245 wakes (11%); 8.3M tokens of context at their start, about 20M read, an upper bound |
| #1446 | `mesa help --agent` prints an index, one command on request | about 34,300 tokens per read (37,000 less an 8,000-character index) |
| #1447 | `mesa tasks` in a window lists the caller's open tasks, short | about 12,600 tokens per read on the owner's profile (545 characters measured for the short list) |
| #1448 | `mesa worker` prints a short receipt with `next` | about 420 tokens per start (1,660 characters to under 400), re-read by every later request |

## What this changes in the epic

- #1348: part 3's `mesa worker --ready` prints one short receipt per task (#1448) and ends with `next`; part 4 must not turn a worker's sleep into `ended` news, or it adds the wakes #1445 removes.
- #1349: no change; its `waiting` report names the prompt's id, tool and summary in one line.
- #1350: a `mesa worker` card reads the worker by id from the receipt (`worker`), not from the receipt's other fields, since #1448 drops them by default.

## Method notes

- The throwaway run trusted its scratch folder in Claude Code once (the coordinator stopped on the trust prompt) and was cleaned up after: sessions stopped, profile removed.
- The coordinator transcripts are the owner's; only counts were read from them. The live run's workers were Haiku, which does not change the coordinator's cost.
