# Bot monitors

In **New bot > Monitoring**, choose a starter. Under **Sources**, keep the suggested tool or select it to change it. Choose **Add source** to include another. You can search the list or type a custom tool name and select it. Give each source its own job, project, environment or query. Use **What to watch** for instructions that apply to the whole list.

The bot checks all sources together on one schedule. Choose an agent that can read them. Adding a tool by name does not install it or grant access. Expand **Connection and setup** for each source to see how to connect it. Keep keys, tokens and private log samples out of the form.

| Starter | Suggested source | Default check, local time |
| --- | --- | --- |
| E2E Guardian | Bitrise builds, steps and test results | Weekdays at 06:00 |
| CI Guardian | Jenkins MCP with job and build log access | Every 15 minutes |
| Incident Triage | Sentry issues and events | Every 15 minutes |
| Infrastructure Watch | Google Cloud Monitoring or its Slack notifications | Every 15 minutes |

The main check starts on when you create the bot. Each check uses an agent turn, up to 96 a day at 15-minute intervals. The starters use Trust and ask for an investigation in Home. Trust allows commands and edits. The requested response guides the agent. Use scoped read-only provider credentials to enforce access limits.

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
4. Open **Schedule**, expand the monitor and choose **Run now**. This starts a real check with the selected response. Look in Home for the source and results. An Automation marked done means the prompt was delivered. If a connection is missing, open the bot's chat, check the agent's MCP settings, sign in and reopen **Edit monitor**. Configured means the agent has a server entry. Only a successful read confirms access.

## Add another monitor

Open **Schedule > Add monitor**. Choose the sources and their scopes, then the project and response. Under **Connection and setup**, you can select a configured MCP server for each source. Choose when to check and whether to ask before each check. Ticket and draft PR actions start with approval required. Existing bot permissions still apply. Edit or switch off individual monitors in Schedule. Automations shows each run and lets you remove rules.

A schedule needs the profile scheduler and a signed-in, awake machine. Missed checks coalesce within the local day. Older scheduled checks expire. The bot is asked to group duplicates by build or incident ID and track the investigation in its Items.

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
