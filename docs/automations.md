# Automations

Automations are optional, profile-local rules. With none defined, Mesa behaves as before. Rule management is available in the Automations screen and with `mesa automations list|add|edit|remove|enable|disable --json`. Creating or enabling a rule never installs a scheduler or starts a run. Install, uninstall, status and pending approvals are also available there.

Add one rule as YAML or JSON:

```sh
mesa --profile work automations add '{name: refresh-docs, project: lantern-cove, when: cron, cron: "*/2 * * * *", run: refresh, notes: false, agent: claude, guardrail: ask}' --json
mesa --profile work automations list --json
mesa --profile work automations disable refresh-docs --json
mesa --profile work automations enable refresh-docs --json
mesa --profile work automations remove refresh-docs --json
```

Choose **Run now** on a desktop rule or under **Work > Automations** on the phone. Turning a schedule off leaves manual runs available. A pull request, ticket or bot request rule needs a matching event still waiting on the Mac. Mesa explains what is missing and asks for confirmation when required. Work shows the last ten runs and identifies those started from the phone.

From the CLI, use `mesa automations plan <name> --json`. If it returns a reason, wait for the missing input. Otherwise review the target and pass the returned revision to `mesa automations run <name> --revision <revision> --json`. Add `--yes` only after approving a plan with `ask` set. If the rule or event changed, review a fresh plan. The command returns the run ID once the Mac records the start. Check `mesa automations status --json` for the outcome.

The private file is `~/.mesa/work/automations.yaml`, an array of rules. Rule names are unique ignoring case; the project must already be registered. In the app, Add automation asks for a trigger, action, and permission. Notes start off, the agent defaults to Claude Code, and permission starts at Ask. Removing asks for confirmation.

| Trigger | Required detail |
| --- | --- |
| `when: cron` | `cron: "*/2 * * * *"`: minute, hour, day of month, month, weekday |
| `when: file` | `file: docs/spec.md`: path within the project |
| `when: state` | `state: idle`: working, waiting-permission, waiting-question, idle, done or failed |
| `when: pr` | `pr: check-failed`: opened, check-failed, checks-passed, review-asked (your review), review or comment, on an open pull request of the project |
| `when: ticket` | optional `view: Sprint`: one of the project's followed ticket views; without it, every followed view |

A pull request rule reads the project's forge from its `origin` remote: GitHub with `gh`, Bitbucket Cloud with `twg` (`mesa prs setup` shows whether each is ready). Each tick lists the open pull requests with their checks, reviews and comments; Bitbucket's failed checks are the head commit's build statuses. A fork's pull request never triggers. The first look records what is there and queues nothing; each later event queues one run, once. A CLI that is missing, signed out or not answering queues nothing, and `automations status --json` shows it under `forges`.

A ticket rule reads the project's followed ticket views through its tracker, as `mesa tickets <project>` does. Each view's first read records what it lists and queues nothing; each ticket that newly appears in a watched view then queues one run, once. A project that follows no view, or whose source is not connected or needs a reconnect, queues nothing, and `automations status --json` shows it under `trackers`.

An event rule's run knows its event. A `pr` run's goal or prompt is followed by the block PR events write: the pull request's link, the event, the check's name or the author, and quoted text only from a trusted author (GitHub's owners, members and collaborators) inside the untrusted-text fence; a Bitbucket author is named but never quoted. `run: open` on a `pr` rule starts the session in a worktree on the pull request's branch, unless an unended session already holds that branch: then the event is typed into it as a PR event would be, only while it is idle, with a decision receipt of the board's placement, and the run fails saying why when it is not. `run: open` on a `ticket` rule starts as `mesa open --from <ticket id>` does, the rule's goal after the ticket's. The run's receipt names the event id under `event`.

Cron supports numeric values, `*`, comma lists, inclusive ranges and positive steps. Weekday 0 or 7 means Sunday. It uses local time. Invalid ranges, missing detail, unknown fields and details for a different trigger or action are refused before writes.

| Action | Details |
| --- | --- |
| `run: skill` | Required `skill`; optional `args` array, each a literal argument |
| `run: send` | Required Mesa `session` ID and `prompt` |
| `run: open` | Required `goal` |
| `run: refresh` | Optional `notes: false` to avoid notes runs |
| `run: ask` | Required `bot` and `prompt`: what `mesa bots ask` would type into the bot's Home |

Skill, Open and Refresh can specify `agent: claude` or `agent: codex`. Every rule must explicitly choose `guardrail: ask` or `guardrail: allow`, except a bot's, which starts as `allow`; Allow never implies overriding Mesa's blocking guardrails. An absent `enabled` means true.

A `run: ask` rule belongs to its bot. It takes the bot's project when none is given (General for a bot with none, on a `cron` or `state` trigger), follows the bot's new name, is listed under `rules` by `mesa bots show <name> --json`, and is turned off when the bot is removed. A run opens the bot's Home when there is none. While the Home works or waits on the person the run stays queued, by the rule PR events use, and a `cron` rule has one waiting run at most. With `guardrail: ask` each run also shows in the Inbox until it is approved or cancelled. A bot's own sessions cannot add or change a rule: it proposes one in its chat.

A bot's Heartbeat and check-ins are such rules too, with a `preset` in place of the prompt. `mesa bots heartbeat` and `mesa bots checkins` make them and `mesa automations add` refuses one. A bot cannot add, change or remove a rule: it proposes one (`mesa bots propose rule`), and the person applies it. A run that is not to happen now ends as `skipped` with its reason: `busy` (a Heartbeat only), `paused`, `budget` or `no active goal`.

While a bot is paused its other rules' runs stay queued, one per rule: what a `pr`, `ticket`, `state` or `file` rule would see next is left for the ticks after `mesa bots resume`.

## Change-aware refresh

`mesa import refresh --project <slug> --changed-only [--no-notes] --json` checks every selected item before writing. It compares [Confluence `version.number`](https://developer.atlassian.com/cloud/confluence/rest/v2/api-group-page/#api-pages-id-get), [Jira `fields.updated`](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issues/#api-rest-api-3-issue-issueidorkey-get), [Notion `last_edited_time`](https://developers.notion.com/reference/page), [ClickUp `date_updated`](https://developer.clickup.com/reference/gettask) (a task's, or a Doc page's), [Linear `updatedAt`](https://linear.app/developers/graphql) (an issue's, project's, or document's), and the SHA-256 of a web page's HTML. Native unchanged items need only a metadata GET; public web pages need a GET to hash their content. Each snapshot keeps the revision of the content actually fetched. Legacy snapshots without one refresh once to seed it.

One receipt lists checked, skipped, and refreshed ids. Skipped items create no snapshot and run no agent. All source reads must succeed before the first snapshot write; an inaccessible item leaves earlier snapshots and notes intact. Changed notes run in batches of at most 50, preserving the existing locked-note and `<!-- keep -->` behavior. Change-aware notes use Claude by default, even if the project's default is Antigravity. The core caller may explicitly choose Codex. Write notes can be turned off.

The project's Context tab has **Refresh changed items** and shows the last check's counts. Ordinary per-item Refresh and CLI refresh without `--changed-only` keep their prior behavior. A failed notes run leaves its new snapshots and reports the failure. Changed notes are marked pending in the profile before snapshot writes. The next check still preflights every source, then retries failed or unattempted notes from the existing snapshots, without creating duplicate snapshots. `notesRetried` lists those ids. Locked notes stay pending until unlocked; Write notes off leaves pending work alone.


Install explicitly after adding rules:

```sh
mesa --profile work automations install --json
mesa --profile work automations status --json
mesa --profile work automations approve RUN_ID --json
mesa --profile work automations cancel RUN_ID --json
mesa --profile work automations uninstall --json
```

Installation creates only `~/Library/LaunchAgents/com.mesa.automations.work.plist` in the logged-in user's GUI domain. It calls the same absolute Mesa CLI, with an explicit PATH, UTF-8 locale and profile working directory, every 30 seconds. Source tokens stay in that user's Keychain. The app can be closed. `automations tick --json` runs one observation/dispatch pass when installed; otherwise it is inert.

Cron uses local time. Restricted day-of-month and weekday fields match either one. Missed schedule occurrences coalesce to the latest due minute; a restart does not replay every missed interval. Files and Faro state transitions establish a baseline on their first observation. Polling cannot detect a change reverted before the next tick. One profile worker runs queued actions serially. Ask creates a saved pending approval; approving it lets that occurrence pass an ask, but never bypasses a block. Allow still uses the project's normal guardrail.

The Automations screen shows pending approvals and recent runs. The project Context tab shows its refresh rules and their saved last results. Board sessions show the rule that created them. A removed, disabled or changed definition cannot launch its saved queued action. Pending approvals survive a restart. After an interrupted worker, in-progress actions are marked failed with an uncertain outcome and are not replayed automatically.

Uninstall cancels waiting work, unloads this profile's job, removes its plist and stops sessions created by its automation runs. Existing sessions that received a send remain yours. If an owned tick is still stopping, the command reports that and can be retried. It preserves other jobs and profiles. Runtime state and audit receipts remain as history until you remove the disposable profile and vault. Each automation audit links its normal action receipt; each refresh has one separate refresh audit with item counts. Routine audit entries do not populate meaningful project history.

Failures stay in the private run ledger and appear in the Inbox with the source's reconnect or Notion re-share guidance. Review automation opens its saved history. Earlier snapshots and notes survive a source preflight failure. Notification Settings has an Automation failure delivery choice; quiet mode and muted kinds apply to background delivery too.

A bundled Mesa app supplies its notification executable when installing from the app. For an installation from a terminal before packaging, set `MESA_NOTIFICATION_HELPER` to the absolute `Mesa.app/Contents/MacOS/mesa-desktop` executable when running `automations install`. The job retains that path in its private plist. It posts notifications through a short-lived notification-only process without opening the desktop or asking for permission. Enable notifications in bundled Mesa first. `mesa notifications deliver --json` reports unavailable/denied delivery as well as accepted attempts; the Inbox keeps the notice in every case.

The app and scheduler claim each notice through the same durable Inbox owner before attempting native delivery. A restart does not repeat a claimed attempt. If macOS rejects a send after the claim, only the banner is lost; the Inbox remains. A missing helper or denied permission leaves the notice pending. Notification clicks retain their profile and open Automations for a failed rule.
