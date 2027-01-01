# Bot inbox and memory

A bot's Home stays with its project. Use it to follow requests, supervise workers and decide which changes to keep.

## Triage the work list

Open **Home**. Start with **Needs you**, open the item and read the evidence in Chat before approving a change. **In progress** includes work the bot handles itself. On an open finding, choose **Fix in session** to check and fix it in a new worktree of your own. Compare **Planned** with the current goal before assigning more work. Check **Closed** for the outcome.

## Ask from a ticket or pull request

Enable Asks for the bot. Choose trusted people and places. For a ticket, use the label `bot:scout`. For supported comments, put `@mesa scout` at the start. Include the requested outcome and what the bot must leave alone. Check [Tasks](/docs/tickets) or [Reviews](/docs/reviews) for the original discussion.

## Review memory and proposals

Keep durable facts in the bot's memory and project decisions in the [vault](/docs/vault). Run `mesa bots show scout` to check the current setup. Starting a fresh Home keeps the bot's purpose, memory and goals.

Review a proposed change before applying it. Check the reason and how the change affects access or scheduled work. Use [proposal commands](/docs/cli#mesa-bots-proposals) to inspect pending changes.

## Keep a dashboard

Ask the bot to summarize progress in its Dashboard. Inspect the draft. Keep a useful version so you can go back to it, or discard a draft that lost an important detail. See [dashboard commands](/docs/cli#mesa-bots-dashboard).
