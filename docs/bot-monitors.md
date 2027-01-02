# Bot monitors

In **New bot > Monitoring**, choose a starter. Under **Sources**, keep the suggested tool or select it to change it. Choose **Add source** to include another. You can search the list or type a custom tool name and select it. Give each source its own job, project, environment or query. Use **What to watch** for instructions that apply to the whole list.

The bot checks all sources together on one schedule. Choose an agent that can read them. Adding a tool by name does not install it or grant access. Expand **Connection and setup** for each source to see how to connect it. Keep keys, tokens and private log samples out of the form.

| Starter | Suggested source | Default check, local time |
| --- | --- | --- |
| E2E Guardian | Bitrise builds, steps and test results | Weekdays at 06:00 |
| CI Guardian | Jenkins MCP with job and build log access | Every 15 minutes |
| Incident Triage | Sentry issues and events | Every 15 minutes |
| Infrastructure Watch | Google Cloud Monitoring or its Slack notifications | Every 15 minutes |

The main check starts on when you create the bot. By default each check uses an agent turn, up to 96 in a 24-hour day at 15-minute intervals. This is a schedule limit. Actual dispatches appear in Schedule. The starters use Trust and ask for an investigation in a separate check. Trust allows commands and edits. The requested response guides the agent. Use scoped read-only provider credentials to enforce access limits.

## Read status first

Existing rules keep their schedules, prompts, agent connections and permissions. There is no migration. In New bot or Schedule > Add monitor, choose **Read status first** separately for each source whose status alone decides when to investigate. Keep **Agent every check** for log patterns, custom queries, Slack channels, individual test steps, missing data outside the cases below or instructions the agent needs to interpret on every check. A name or an MCP connection grants no scheduler access.

| Source | Exact scope | What triggers an investigation |
| --- | --- | --- |
| [Jenkins](https://www.jenkins.io/doc/book/using/remote-access-api/) | Job, for example `mobile/main` | Latest completed build number and result. Failure, unstable, aborted and not built need attention. |
| [Bitrise](https://docs.bitrise.io/en/bitrise-ci/api/managing-an-app-s-builds) | `app-slug/workflow` for a dedicated daily E2E workflow | Today's latest completed build failed or aborted, or no run today. Schedule after expected completion. All triggers count, including manual runs. A workflow still running with no completed result is unavailable. |
| [Sentry](https://docs.sentry.io/api/events/list-an-organizations-issues/) | `organization/project/environment`, omit the last segment for all environments | Changes in unresolved issue IDs, regression substatus, priority or level within the API's search window. Use `production` for production triage. |
| [Google Cloud Monitoring](https://docs.cloud.google.com/monitoring/api/ref_v3/rest/v3/projects.alerts/list) | Project ID | Open alert identities or policy severity change in the project's metrics scope. |

Use letters and digits from the ASCII alphabet, dots, underscores or hyphens in each segment, up to 100 characters. No wildcards or URLs. Status is a snapshot. It can miss transitions between polls. Bitrise examines the latest 50 builds. Multi-page issue and alert results are unavailable. Choose the agent for broader coverage.

### Authorize a read

1. Save the monitor. For CLI setup use `--sources '[{"source":"Jenkins","scope":"mobile/main","check":"status"}]'` with the starter, or set those fields on a new scheduled Automation's monitor. To provision first, create with `--enable=` or `"enabled":false`.
2. Expand **Credential account** under Schedule, or copy the source's `monitorStats.sources[].account` from `mesa automations list --json`. This opaque account is specific to bot ID, project, rule name, source and scope. Changing one needs a separate grant. A dry run shows the projected cost before the bot has an ID.
3. Use the login Keychain to provision a generic password with service `mesa.<profile>.monitors` and that account. On Linux use the same service and account as a file named `<service>@<account>` under `~/.mesa/secrets`, directory mode 0700, file mode 0600. Store the value without a trailing newline. Use a trusted credential manager and read-only access limited to the scope. Never put the value in command arguments or a rule.
4. For Jenkins store a JSON object with strings `base` (HTTPS controller URL including any context path), `user` and `token` (API token). For Bitrise store the access token. For Sentry store an issue read token. For Google Cloud store a Monitoring read access token. Supply tokens without a Bearer prefix. Arrange renewal separately, especially for short-lived cloud tokens. Remove the item to revoke scheduler access.
5. Enable the rule when ready. The scheduler reads automatically on due ticks. **Ask** gates the agent delivery. Bot permissions and project guardrails still apply. **Run now** goes directly to the agent and leaves the scheduled comparison alone. Check the first scheduled result to verify the separate credential.

A healthy first check costs no turn. An existing failure, a changed failure and recovery each wake the agent once with the saved response. Mesa groups simultaneous changes, retains the changes while the previous check for that rule is busy and waits for approval when required. An interrupted send is marked failed with an uncertain outcome and is never replayed automatically. Pausing suspends direct reads. Changing or disabling a rule cancels its previous pending work under the normal Automation rules.

A mixed monitor still asks the agent every scheduled check, subject to the usual coalescing. A failed read never replaces the last good comparison. Mesa attempts one GET per distinct scoped source per due tick, with an eight-second deadline, a 1 MiB limit and no redirects. Failures show as unavailable with one Inbox notice when an outage starts. There is no agent retry for a failed read alone.

Schedule and `mesa bots show <name> --json` show the same `monitorStats` as `mesa automations list --json`. Source checks count direct reads, including unavailable checks. Skipped calls count rule checks that needed no new turn. Dispatched turns count successful scheduled prompt deliveries in the ledger, with manual turns separate. These counts do not measure provider billing or confirm an investigation finished. A weekly cost, when known, uses recent dispatch frequency for status-only monitors and the schedule for mixed and agent-only monitors. Waiting changes include the observation time. When one check prompt fills, the next batch waits in a separate run. The ledger keeps comparison fingerprints and short status summaries, never credentials or raw responses.

## Review findings

Home separates **Findings** from **Planned** work on the same bot. A finding records an observation. Opening it shows the evidence, what would resolve it and a suggested next step when the bot supplied one. **Copy suggestion** copies text. **Ask for a suggestion** uses one Home message to request advice for an older finding. It uses the bot's current permissions and does not authorize the fix.

**Discard** closes a finding that needs no fix, as not valid, won't fix, a duplicate or already fixed, with a note if you like. Each check reads how earlier findings ended. It leaves a discarded one closed unless new evidence contradicts the reason, closes what a later run shows is fixed as **Recovered** with that run as its reason, and opens the same finding again, with its history, when the problem comes back.

**Fix in session** keeps its session on the finding. Mesa finds that session's pull request by its branch and reads it from GitHub or Bitbucket while the bot's panel is open and at the start of each check. Once merged, the finding says **Fix merged, waiting for a passing check** and stays open until a run that includes the change passes. For a pull request made elsewhere, run `mesa bots items link <id> <url> --fix`. `mesa bots items fixes <name>` reads them now.

When a check sees a finding again, it is **Last confirmed** then, with what was seen. After three checks in a row that read its source and did not see it, it says it may be gone. A check that could not read the source does not count. **Check again** asks the bot about that one finding now, in Home, and the bot confirms it, closes it as recovered or says why it cannot tell. It fixes nothing and starts no run.

**Snooze** in the state menu puts any open item in the folded **Snoozed** group for 1 day to 30 days (`mesa bots items snooze <id> --days <n>` takes up to 90). It comes back by itself, and at once when the bot asks something about it. Checks still confirm or close a finding meanwhile.

To clear a long list, choose **Select items** at the top of the panel, select rows or whole groups, and move, snooze or close them together. Items that did not change stay selected, each with the reason. One that waits on you is closed only after you say so. In the bot's settings, **Mark items as stale after** marks what has not changed for that many days. It closes nothing.

When you discard a duplicate, pick the finding that covers it: that one takes over its links and fixes.

The state menu moves an open item between **Findings** and **Planned** without starting a worker. Both `mesa tasks --ready` and `mesa worker <project> --ready` exclude findings until they become plans. Work underway, questions and closed items keep their own groups. Older Home items are recognized when the item's author and preceding message match a recorded monitor run. When the history is missing, the old grouping is kept.

## Change a schedule

Under **Comes with**, click the time on any scheduled rule. Pick **Interval**, **Daily**, **Weekly**, **Monthly** or **Cron**. For an interval, enter a number and choose minutes or hours. Mesa checks that each interval fits evenly into an hour or a day. Select active days, read the summary and choose **Apply schedule**. The switch beside each schedule controls whether it runs. **Reset to default** restores the starter's timing.

For example, preview an incident check every two hours on weekdays with `mesa bots create triage --template incident-triage --schedules '{"sentry":"0 */2 * * 1-5"}' --dry-run --json`. Use the rule names from `mesa bots templates --json`.

## Ticket views

In Ticket triage or Bug investigation, open **Ticket view**. Search saved views or choose **New view** and a tracker. Save the view to select it in this draft. For a Jira epic, choose **Epic** and enter its key. The saved view includes the epic and its direct children, subject to your filters. A view uses its own tracker even if you change the chat project.

Ticket triage checks for changes at 09:00 by default. The first check records a baseline. Unchanged tickets use no agent turn. **Suggest in chat** is the default. **Update tickets** (`--update-tickets`) asks the agent to update related ticket descriptions and links automatically. The agent needs tracker write access. These instructions guide the agent. Use tracker permissions to enforce limits.

## Check access

1. For Jenkins, choose the agent that already has Jenkins MCP enabled. Enter the folder or job name. For direct Sentry or Bitrise checks, choose an agent signed in to that service.
2. For Google Cloud alerts without a daily user login, use an existing [Cloud Monitoring Slack notification channel](https://cloud.google.com/monitoring/support/notification-options#slack) or ask the workspace admin to connect one and add it to the relevant alert policies. On the Google Cloud row, open **Connection and setup** and enter the channel under **Read through Slack instead**. The bot needs an agent with Slack search access to the channel, including app messages. Mesa's Slack mention connection alone cannot do this.
3. To investigate Google Cloud directly, give the agent approved read access to Monitoring and sign in through Cloud logs for logs. A [user session can expire](https://cloud.google.com/docs/authentication/reauthentication). For unattended direct access ask your administrator about [Workload Identity Federation](https://cloud.google.com/iam/docs/workload-identity-federation) if your environment has a suitable identity provider. Slack alone cannot verify cloud logs.
4. Open **Schedule**, expand the monitor and choose **Run now**. This starts a real check with the selected response. Open Latest checks in Home or the run in Chats for the source and results. An Automation marked done means the prompt was delivered. The rule's last run in Schedule says what the check recorded. If a connection is missing, open the bot's chat, check the agent's MCP settings, sign in and reopen **Edit monitor**. Configured means the agent has a server entry. Only a successful read confirms access.

## Check conversations

Each dispatch, including Run now, starts a fresh Chat conversation, even when Home uses Terminal. This lets an unattended check accept its first prompt without a terminal wake hook. The check runs with the bot's purpose, permissions, model and tools. It shares the bot's checkout and sends one prompt. Home stays available for questions. The next dispatch puts the previous idle check for that rule to sleep, preserving its transcript. A check waiting for input or working with a worker keeps its place. Only a separate worker for a fix needs its own worktree.

Each check records how it went with `mesa bots checked "<what it read>"`, adding `--found` for a new or changed finding and `--blocked "<source: setup step>"` for a source it could not read. The Inbox and a paired phone tell you of a finding, of a source that could not be read and of a check whose turn failed. They say so once until a check works again. A healthy check is quiet. A check that records nothing ends with the usual finished notice.

Home lists the latest check for each rule. Chats lists previous runs. In `mesa automations status --json`, a check has `result.check` and `result.session`. Match the run ID to `automation.run` in `mesa sessions --bots --json`.

## Edit a monitor

Open the bot's settings with the gear in its panel, then **Schedule**, and expand the monitor to see its source and timing. Choose **Edit monitor** to change sources, scope, connection, response, schedule or permission. Choose **Edit schedule** to go straight to timing on a saved monitor. Switching an existing source to **Read status first** requires the scoped credential described above.

## Add another monitor

Open **Schedule > Add monitor**. Choose the sources and their scopes, then the project and response. Under **Connection and setup**, you can select a configured MCP server for each source. Choose when to check and whether to ask before each check. Ticket and draft PR actions start with approval required. Existing bot permissions still apply. Edit or switch off individual monitors in Schedule. Automations shows each run and lets you remove rules.

A schedule needs the profile scheduler and a signed-in, awake machine. Past the bot's weekly budget scheduled checks are skipped and the Inbox says so once. **Read status first** reads nothing meanwhile, so a change is still new afterwards. **Run now** still runs a monitor. Missed checks coalesce within the local day. Older routine checks expire. Observed status changes waiting for delivery survive overnight. The bot is asked to group duplicates by build or incident ID and track the investigation in its Items.

For a webhook, use an existing trusted relay that verifies the sender. Have it atomically replace a small, ignored file in the registered checkout with a unique event ID. Select **Webhook** and enter the relative path, for example `.events/build.id`. The first tick sets a baseline. Subsequent changes wake the bot at the next tick, normally within 30 seconds. Repeated IDs for the same rule are ignored while in run history. Several writes between ticks can become one check, so give the agent access to the source to read all changes. Mesa opens no public listener.

## CLI

Preview a starter without creating a bot or installing anything.

```sh
mesa bots templates --json
mesa bots create build-watch --template ci-guardian --project lantern-cove --watch "Check the nightly build" --dry-run --json
```

To replace the suggested source, pass a JSON list with `--sources`. Set `channel` on individual rows to read their notifications through Slack. Use `server` to name an existing MCP connection.

```sh
mesa bots create triage --template incident-triage --project lantern-cove --sources '[{"source":"Datadog","scope":"env:prod"},{"source":"Night Watch","server":"night-watch"},{"source":"Slack","channel":"#ops"}]' --dry-run --json
```

Remove `--dry-run` to create it. Without `--sources`, use `--channel '#alerts'` to read notifications through Slack, `--channel=` to clear a saved channel, or `--enable=` to leave the monitor off. Run `mesa automations status --json` to check the scheduler. Installing it with `mesa automations install` is a separate action.

To add a monitor to an existing bot, use the usual Automation commands.

```sh
mesa automations add '{"name":"checkout errors","run":"ask","bot":"build-watch","when":"cron","cron":"*/15 * * * 1-5","monitor":{"source":"Sentry","response":"investigate"},"prompt":"Check new production checkout errors"}' --json
```
