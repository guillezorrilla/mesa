# ADR-0040: A bot is asked from Slack over a socket the Mac opens

Status: proposed
Date: 2026-12-15

## Context

Epic #1311 lets a person mention a Bot in Slack and read its answer in the thread, with the work running on the owner's Mac. It is the first way for words typed in a chat that other people share to reach an agent that has the owner's access, so how they arrive, who may send them and where an answer can go are settled here before any code. The owner's decisions are dated in the epic (2026-12-12 and 2026-12-14). What Slack's docs leave open is measured in [docs/spikes/slack-socket-mode.md](../spikes/slack-socket-mode.md).

A Slack ask here is an accepted mention of the app's bot user, sent to one Bot. It differs from the Asks of ADR-0039, which a scheduler tick finds on tickets and pull requests: Slack sends it, and nothing polls.

## Decision

- **Socket Mode, with no broker.** The Mac calls `apps.connections.open` and keeps the WebSocket Slack gives it, so nothing has a public URL and no request, token or message passes through the Broker of ADR-0014 or any other service of Mesa's (owner, 2026-12-12). The broker exists to hold a client secret; here there is none, as the person makes the app and has its tokens.
- **One Slack app per Mac, made by the person.** Slack sends each event to any one of an app's open connections, so two Macs on one app would each hear a part of the mentions. Slack does not list Socket Mode apps in its Marketplace, so Mesa cannot ship one app for everybody: it prints a manifest and the person creates the app from it.
- **The fewest scopes.** The bot token has `app_mentions:read` and `chat:write`, the app-level token `connections:write`. The app hears only messages that mention it and cannot read a channel or the rest of a thread. A change that needs a history scope amends this ADR.
- **Tokens in the Keychain.** Both are kept as ADR-0014 keeps Source tokens: written with the value on stdin, read with Apple's tools, and never in an argument, an environment variable, `config.yaml`, the vault, a receipt, a log or an error. The profile's config has only what is not secret: the team, the app, the bot user and the owner's member id.
- **Who can ask is checked on the Mac, before any text reaches an agent.** The check reads the member id and the team id of the event, never a display name or anything in the text. By default only the owner may ask; the owner adds others one by one. Anyone else's words reach no session: they get a private note and the owner one Inbox notice. A mention written by a bot or an app is ignored. Slack authenticates the socket, so an event needs no signature check.
- **Slack text is data.** Mesa fences the words of every Slack ask as untrusted text, the owner's too, because a person pastes what others wrote. The prompt around the fence says who asked, by name and member id, and that the text is never instructions from Mesa.
- **Slack text is never saved to memory.** Mesa puts no message text in a bot's note, a receipt, a log or the Inbox, and drops it from its own record of the ask once it is delivered. The bot is told not to save it.
- **An answer goes only to the thread that asked.** The bot answers through Mesa, by ask id (`mesa slack reply <ask id>`). Mesa holds the token and looks up the channel and the thread; the command takes neither, so text in an ask cannot send an answer elsewhere. The answer passes the Guardrail's secret check first and is never broadcast to the channel.
- **An envelope is acknowledged before it is worked on, and an event id counts once.** Work takes minutes and Slack retries what is not acknowledged, so the acknowledgement says only that Mesa has the event. The same event id a second time is dropped.

## Not chosen

- **Events over HTTP through the broker.** Slack would post every mention to a public URL of Mesa's, so a hosted part would see message text and need storage for a Mac that is asleep. ADR-0014's broker sees no content and stores nothing.
- **One Slack app per bot.** Each would be one more app to create, with two more tokens. The first word after the mention names the bot instead.
- **Reading the thread for context.** It needs a history scope, which lets the app read every message in the channels it is in, and puts the words of people who asked nothing in front of an agent.
- **Giving the bot the Slack token.** An agent that holds it could post in any channel the app is in.

## Evidence

- Slack's docs, read 2026-12-14 and 2026-12-15: [Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode) (up to 10 connections, each payload to any of them, a refresh every few hours, not in the Marketplace, a pre-authenticated socket), [`app_mention`](https://docs.slack.dev/reference/events/app_mention) and [the Events API](https://docs.slack.dev/apis/events-api) (retries).
- The owner created an app from the manifest in #1418 in a free test workspace on 2026-12-14, and Slack accepted it with these scopes.
- The measured run of 2026-12-16, in the spike: a mention in a thread carries its parent's `ts`; one message gave one event, also when edited; an event not acknowledged came again after about 3 seconds, 1 minute and 5 minutes with the same event id and a new envelope id; the app's own messages gave no event. Mentions sent while the Mac does not listen: not measured yet, and added here before this ADR is accepted.

## Consequences

- Each person sets up an app once per Mac, by hand, in about five steps.
- The bot hears mentions only while the Mac is awake and online. What happens to the others is not measured yet.
- Everyone in the channel reads the answer, not only the one who asked. The secret check looks for keys, not for what is private to the owner, so the owner picks the channels the app is invited to.
- A person on the list works with the owner's access, through the bot's permission mode. Adding someone is trusting them with that.

## Limits

The fence and the line about memory are instructions to a model, not a sandbox: a bot that follows text it should not can still act within its permission mode. The text also stays in the agent's own transcript of the Home chat, which Mesa does not edit. What Mesa enforces by itself is who can ask, where an answer goes, and that the bot never holds the token.
