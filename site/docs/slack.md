# Connect Slack

Use a Slack mention to ask a bot a question in its project. The Slack app belongs to your workspace. Start with [one bot](/docs/bots) and a channel where you can test privately.

## Create your Slack app

1. On the Mac that will receive requests, open the bot's settings with the gear, then **Where it can be asked**. Choose **Connect** beside Slack.
2. Select **Open Slack**, sign in to the right workspace and create the app from the manifest. If the page is empty, expand the fallback in Mesa and paste the manifest.
3. Create an app-level token with `connections:write`. Copy it into Mesa. Follow the setup step for messages received while your Mac sleeps.
4. Install the app to the workspace. Paste the bot token from **OAuth & Permissions** into Mesa. Tokens stay in the Mac's Keychain. Keep them out of conversations and shell history.
5. Copy your member ID from your Slack profile. Identify yourself in the setup and invite the app to the channel.

## Send a test mention

Mention the installed app, then the bot's name and a complete request. For example, **@Mesa scout Which files import station IDs? Please read only.** Scout receives the mention, so include any context from earlier messages.

In Mesa, watch the chat the bot opens for that thread, listed under the bot. Later mentions in the thread go to the same chat, one at a time. A bot has up to three such chats awake at once, and one not used for three days sleeps until the next mention. Look for the reply in the original Slack thread.

## Allow a teammate

Only you can ask at first. Check `mesa slack askers list`. For a trusted teammate, use `mesa slack askers add MEMBER_ID`. Remove access with `mesa slack askers remove MEMBER_ID`. The bot runs with your permissions. Review its project, tools and limits first.

## Troubleshoot delivery

Run `mesa slack status` on the receiving machine. Check that the app was invited, the member ID is allowed and the bot is active. Use [Slack commands](/docs/cli#slack) for the default bot, incoming asks and disconnection. Check [goals and budgets](/docs/goals) if the request arrived but no work started.
