# ADR-0016: Optional automation runs use a profile-owned GUI LaunchAgent

Status: accepted
Date: 2026-10-02

## Context

#39 needs local schedule, file and Faro-state rules, explicit installation, project serialization, approval and source refresh while the desktop app is closed. Source tokens already belong to the user's Keychain (ADR-0014). Session and import behavior already has core owners (ADR-0008). A system daemon would use a different account and Keychain context.

## Decision

`automations install` creates `~/Library/LaunchAgents/com.mesa.automations.<profile>.plist` and bootstraps it in `gui/<uid>`. The plist runs `automations tick` every 30 seconds and at load. Rule edits, reads, app startup and an uninstalled tick never install anything. The existing injected `MesaDeps.self` is the only CLI resolver: both its executable and CLI arguments are retained. WorkingDirectory is the initialized profile root. HOME, PATH, a UTF-8 locale and the optional broker URL are explicit; API keys and source tokens are not copied into the plist. The logged-in user's CLI reads the same macOS Keychain as an interactive invocation.

Cron has five numeric fields in local time, Sunday 0 or 7, and the usual OR between restricted day-of-month and weekday. Each tick looks at actual elapsed minutes, including repeated or missing minutes at daylight-saving changes. Missed occurrences coalesce to the latest matching minute per rule. Backward clock movement does not move the saved observation time backward. File rules compare file bytes, establish a baseline first, and reject traversal, Git internals and symlinks. Polling cannot see a write reverted between ticks. State rules establish a baseline, then use the Session Board's Faro-classified transitions. Their original confidence and decision probabilities stay with the queued trigger.

`automation-state.yaml` is private profile data. Observations, frozen rule definitions, pending approvals and results persist together through atomic writes under a short state lock. A saved worker claim serializes the entire profile, which is stricter than whole-project serialization. A later tick can observe and queue another event while a worker runs. Pending Ask rules need `automations approve`; Allow rules still run the normal project guardrail. Approval passes an ask, never a block. Disabled, removed or changed definitions cannot dispatch their saved work.

The dispatcher calls the existing skill, send, open and import services. Created sessions carry the rule and run id before the provider starts. An automation audit references the normal action receipt; a refresh still has exactly one refresh receipt with checked/skipped/refreshed ids. Ordinary automation audits stay out of meaningful history. Source content and notes keep the existing refresh policy, including failed-notes recovery and keep blocks.

Install and uninstall hold a durable lifecycle claim across asynchronous launchctl calls; a competing call reports locked instead of completing early. An interrupted installation with no loaded job reports explicit uninstall/reinstall recovery instructions. After a worker exits unexpectedly, the next tick stops any remaining sessions created by its running actions before marking those actions failed without replaying them, then dispatches saved queued work. A failed stop leaves cleanup pending for the next tick. Send and open are not automatically replayed. A crash can happen after an external action succeeds, so the failure explicitly leaves the outcome uncertain. Approvals and queued events survive a restart.

Uninstall first disables dispatch and cancels waiting work, then unloads only this profile's job and removes its owned plist. It stops only sessions whose persisted automation run id belongs to the profile's ledger and waits for its dispatcher to exit. If stopping fails or a manually invoked tick remains active, uninstall reports the failure and retains a stopping marker for retry. Other sessions, profiles and LaunchAgents are untouched. An existing unowned plist is refused.

## Evidence

`automations/scheduler.test.ts` exercises the public core API with a controlled clock, filesystem, source reads, launchctl runner and normal session owners. CLI and desktop checks exercise installation controls and durable approvals through their real command definitions. Real LaunchAgent and app qualification are recorded separately in `docs/spikes/automation-scheduler-qualification.md`.

## Consequences

No cloud scheduler, filesystem watcher library or additional cron dependency is needed. One profile worker limits throughput, and file/state events shorter than the polling interval can be missed. Full run history remains in the profile ledger; partition it if its size makes reads expensive. Refresh audits remain separate from meaningful project knowledge.

## Amendment 2026-10-02: background failure notifications (#424)

The automation run ledger owns failure events. The existing Inbox projects failed runs, preserving their saved source guidance and read/clear marks; no second failure-event file is introduced. A new automation notification kind uses the existing quiet and off/silent/sound policy.

The bundled app's Rust notification owner also has an explicit notification-only entrypoint. The desktop bridge supplies its absolute executable to CLI callers, and explicit scheduler installation retains that path as `MESA_NOTIFICATION_HELPER`. Terminal installations can provide the same path. No window, permission prompt, AppleScript notification, additional daemon or hosted relay is needed. Delivery diagnostics report an unavailable helper or denied permission without acknowledging the notice.

Both desktop and background paths claim through a short, synchronous Inbox delivery lock. Claims persist before a native attempt, matching the existing at-most-once policy. A crash or native rejection after claiming may lose the banner, but the Inbox remains; denied permission or absent helper leaves delivery pending. The native request identifier retains the originating profile and Automations destination across process restart.

## Amendment 2026-12-15: pull request triggers (#1299)

A rule may also say `when: pr` with `pr: opened | check-failed | review | comment`. The tick polls from the Mac, with no webhook and no port (#1298): for each project an enabled pr rule names, it finds the forge from `origin` as PR review does (ADR-0024) and reads the open pull requests once per tick, GitHub with one `gh pr list` (checks, reviews and comments) and Bitbucket Cloud with `twg` (comments and the head commit's build statuses). A fork's pull request is skipped. Each event has a stable id (`<kind>:<number>[:<what>]`, a failed check's completion time in it, so a re-run that fails again is new). As file and state rules do, the first observation is a baseline that queues nothing; the rule's observations then keep the ids of the open pull requests' events, and each id not seen before queues one run with `{kind: pr, pr, event, url, value: <id>}`. A forge that is not ready or does not answer queues nothing and keeps the baseline as it was; its state per project is kept in the ledger under `forges` for `automations status`. Passing the event's text to the run is #1301.

## Amendment 2026-12-15: ticket triggers (#1300)

A rule may also say `when: ticket`, with an optional `view` naming one Ticket view its project follows (an unknown one is refused at `add`). The tick reads each such project's followed views once, through its tracker as `mesa tickets` does (Jira, GitHub Issues, ClickUp or Linear, over the Source's connection), polled from the Mac as #1298 decided. Each view is a baseline the first time it is read, so following a new view later queues nothing for what it already lists; after that, each ticket id not seen in the watched views queues one run with `{kind: ticket, value: <ticket id>, view}`. A ticket moving between watched views is not new, and changes to a ticket already seen are not events. The ids of tickets no longer listed are dropped, so one that leaves and comes back starts a run again. A project with no followed view, a source not connected or needing a reconnect, or a view that does not read queues nothing and keeps the baseline as it was; its state per project is kept in the ledger under `trackers` (`ready`, `no-views`, `not-connected` with the source to connect, or `unavailable` with the reason) for `automations status`.

## Amendment 2026-12-15: checks passed and a review asked of you (#1440)

Two more `pr` events, for the bot templates. `checks-passed` is one event per head commit (`checks-passed:<number>:<sha>`), so a new push is a new event and a re-run is not; a pull request with no checks counts once it has been still for five minutes, as checks take a moment to appear. `review-asked` is a pull request `mesa prs` says needs your review, so one rule decides it in both places. Only a rule that names `review-asked` makes that second read.

## Amendment 2027-01-01: what lands, and looking at it again

Two more `pr` events, for the Release watcher and the Release assistant. `merged` is a pull request merged in the last seven days (`merged:<number>`), read with the same `gh` and `twg`. Both list by last change, so an old merge somebody comments on comes back into the list: a merge before the rule's first look is old by its own time, and the ids of recent ones are kept while they are out of the list. `released` is a tag (`released:<tag>`), read with `git ls-remote --tags origin`: `twg` lists no tags, a tag's own date says nothing of when it was pushed, and a GitHub release always has one. The whole list is the baseline, so it is never partial. Tags that come together are one trigger, as a repository can tag each of its packages.

What a release breaks shows with time, so a rule on either may say `again: "2,8,24"`. A schedule in its place would ask the agent all day when nothing was released. Only the newest event is followed, which bounds the turns, and the looks end with the last hour.

## Amendment 2027-01-02: conflicts, and limits on a pull request rule

One more `pr` event, `conflicted` (`conflicted:<number>`). It is a state and not a moment, so its id goes from the rule's observations once the pull request is seen without conflicts, and the next conflict is new. GitHub's `mergeable` is `UNKNOWN` for a while after each push to the target branch, and Bitbucket's conflicts may not read: both keep what was known, and at the first look count as seen, so neither ever starts a run. GitHub says it in the list the tick reads; Bitbucket needs one read for each pull request, which shares the cache of `mesa prs` (about ten minutes). No new access is needed on either.

A `pr` rule other than `released` may be limited by `author`, `label` and `into`. The limits apply to the events read, before they are compared, and not to the read itself, so rules of one project still share one. A rule's observations are kept by its definition, so one written before this keeps its baseline. Bitbucket has no labels: `label` is refused there at `add`, as a rule that can never run would say nothing.
