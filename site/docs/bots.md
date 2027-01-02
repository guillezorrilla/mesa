# Bots and Slack

Scout investigates a missing forecast, checks the fix and brings a pull request back to the team. Its memory, work list and weekly budget stay in Mesa.

## Give your bot a job

Open **Bots** in the sidebar and choose **+**. Pick a template, such as CI failures, Release watcher or Personal assistant, or start with a goal. A template shows what it does and what it reads, and the rules of most start off until you turn them on. Choose a project and an agent. Try a specific goal such as "Keep station imports green and flag any new failures."

In the first chat, review the milestones your bot proposes. Open **Home** to see which items need you, which are running and which are planned. Use **Goals** to check progress. The gear opens the bot's settings: use **Schedule** there to turn on a Heartbeat or a daily, weekly or monthly check-in.

## Connect Slack

For the guided setup, open **Where it can be asked > Slack > Connect** and follow [Connect Slack](/docs/slack). Or use the CLI:

1. Run `mesa slack manifest --link` and use the link to create your own Slack app. Install it in the workspace. Create an app-level token with **connections:write** and copy the bot token from OAuth & Permissions.
2. Copy your Slack member ID from your profile. Run `mesa slack connect --me YOUR_MEMBER_ID` on the Mac that will run your bot. Paste the two tokens only at the hidden prompts. Mesa checks them and saves them in Keychain.
3. Invite the app into a channel. Mention the app, then the bot name, as in **@Mesa scout Why did forecasts disappear after the deploy?** Include the details in the mention. The app cannot read the rest of the thread.
4. Check `mesa slack status` if nothing arrives. Keep the Mac awake. Each thread gets a chat of its own under the bot, and the bot answers in the thread.

## Choose who can ask

Only you can ask by default. Use `mesa slack askers add MEMBER_ID` for someone you trust. Their requests reach an agent running with your access. Use a read-only bot for questions, set a weekly budget and pause the bot when you need to.

Review [the bot inbox](/docs/bot-work) and [set up milestones and schedules](/docs/goals). For tickets, enable Asks and add the label `bot:scout`. On a supported ticket or pull request start a comment with `@mesa scout`. Review any proposal to change the bot's own settings before applying it.
