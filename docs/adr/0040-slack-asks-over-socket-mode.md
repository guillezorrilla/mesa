# ADR-0040: A bot is asked from Slack over a socket the Mac opens

Status: accepted (owner, 2026-12-15)
Date: 2026-12-15

## Context

Epic #1311 lets a person mention a Bot in Slack and read its answer in the thread, with the work running on the owner's Mac. It is the first way for words typed in a chat that other people share to reach an agent that has the owner's access, so how they arrive, who may send them and where an answer can go are settled here before any code. The owner's decisions are dated in the epic (2026-12-12 and 2026-12-14). What Slack's docs leave open is measured in [docs/spikes/slack-socket-mode.md](../spikes/slack-socket-mode.md).

A Slack ask here is an accepted mention of the app's bot user, sent to one Bot. It differs from the Asks of ADR-0039, which a scheduler tick finds on tickets and pull requests: Slack sends it, and nothing polls.

## Decision

- **Socket Mode, with no broker.** The Mac calls `apps.connections.open` and keeps the WebSocket Slack gives it, so nothing has a public URL and no request, token or message passes through the Broker of ADR-0014 or any other service of Mesa's (owner, 2026-12-12). The broker exists to hold a client secret; here there is none, as the person makes the app and has its tokens.
- **One Slack app per Mac, made by the person.** Slack sends each event to any one of an app's open connections, so two Macs on one app would each hear a part of the mentions. Slack does not list Socket Mode apps in its Marketplace, so Mesa cannot ship one app for everybody: it prints a manifest and the person creates the app from it.
- **Three bot scopes, none that reads messages.** The bot token has `app_mentions:read`, `chat:write` and `users:read`, the app-level token `connections:write`. The app hears only messages that mention it and cannot read a channel or the rest of a thread. `users:read` is there because the owner must see who they allow, and a member id alone does not say (owner, 2026-12-15); it opens the member list and basic profiles, and no messages. A change that needs a history scope amends this ADR.
- **Names are for people to read, never to check.** A person is shown by display name with the member id beside it. The name is text its owner picks, so Mesa cleans it as it cleans other outside text, and the prompt gives it as a label and not as proof of who asked. A channel has no name in Mesa, as that needs `channels:read` (`groups:read` for a private one): it is shown as a link made from the workspace URL of `auth.test` and the channel id.
- **Tokens in the Keychain.** Both are kept as ADR-0014 keeps Source tokens: written with the value on stdin, read with Apple's tools, and never in an argument, an environment variable, `config.yaml`, the vault, a receipt, a log or an error. The profile's config has only what is not secret: the team, the app, the bot user and the owner's member id.
- **Who can ask is checked on the Mac, before any text reaches an agent.** The check reads the event's `user` and the author's team, the event's own `team` field, never a display name or anything in the text. It does not use the envelope's `team_id`, which in Slack's examples is the workspace the app is installed in. A mention whose `team` is missing or is not the connected workspace is refused. Slack's docs do not say what the field holds in a channel shared with another company (see Evidence), so the check never guesses: what is not clearly from the workspace is refused, and the member id must be allowed as well. By default only the owner may ask; the owner adds others one by one. Anyone else's words reach no session: they get a private note and the owner one Inbox notice. A mention written by a bot or an app is ignored. Slack authenticates the socket, so an event needs no signature check.
- **Slack text is data.** Mesa fences the words of every Slack ask as untrusted text, the owner's too, because a person pastes what others wrote. The prompt around the fence says who asked, by member id with the cleaned name beside it, and that the text is never instructions from Mesa.
- **Slack text is never saved to memory.** Mesa puts no message text in a bot's note, a receipt, a log or the Inbox, and keeps it in one place, the saved record of the mention, only until the ask is delivered or refused. The bot is told not to save it.
- **An answer goes only to the thread that asked.** The bot answers through Mesa, by ask id (`mesa slack reply <ask id>`). Mesa holds the token and looks up the channel and the thread; the command takes neither, so text in an ask cannot send an answer elsewhere. The answer passes the Guardrail's secret check first and is never broadcast to the channel.
- **An answer fetches nothing and pings nobody.** Slack's servers fetch every URL in a posted message to preview it, so text that steers the bot could send data out inside a link with no click. Mesa posts every message with `unfurl_links` and `unfurl_media` false, which stops that. It also escapes `&`, `<` and `>` in the bot's words, so `<!channel>`, `<!here>`, `<!everyone>` and a user group's mention show as text; a plain URL still links.
- **A mention is saved, then acknowledged, then worked on, and an event id counts once.** Slack sends again what is not acknowledged in about 3 seconds, and never what is. Acknowledging first would lose the ask if the listener died before saving it; working first would take minutes. So the record, text included, is written before the acknowledgement, and a mention that cannot be saved is not acknowledged, so Slack sends it again. The same event id a second time is acknowledged and dropped.
- **An edit does not change an ask.** An edit of an accepted mention is not heard, as Slack sends no event for it; a mention added to a message by an edit is heard as a new one.

## Not chosen

- **Events over HTTP through the broker.** Slack would post every mention to a public URL of Mesa's, so a hosted part would see message text and need storage for a Mac that is asleep. ADR-0014's broker sees no content and stores nothing.
- **One Slack app per bot.** Each would be one more app to create, with two more tokens. The first word after the mention names the bot instead.
- **Reading the thread for context.** It needs a history scope, which lets the app read every message in the channels it is in, and puts the words of people who asked nothing in front of an agent.
- **Giving the bot the Slack token.** An agent that holds it could post in any channel the app is in.

## Evidence

- Slack's docs, read 2026-12-14 and 2026-12-15: [Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode) (up to 10 connections, each payload to any of them, a refresh every few hours, not in the Marketplace, a pre-authenticated socket), [`app_mention`](https://docs.slack.dev/reference/events/app_mention) and [the Events API](https://docs.slack.dev/apis/events-api) (retries).
- The owner created an app from the manifest in #1418 in a free test workspace on 2026-12-14, and Slack accepted it. That manifest and the measured run had two bot scopes, `app_mentions:read` and `chat:write`. With them, on 2026-12-16, `users.info` answered `missing_scope` and asked for `users:read`, and `conversations.info` asked for `channels:read` (`groups:read` for a private channel). The third scope has not been run; what it opens is from [its page](https://docs.slack.dev/reference/scopes/users.read).
- Links and pings: [unfurling](https://docs.slack.dev/messaging/unfurling-links-in-messages) ("set both `unfurl_links` and `unfurl_media` to `false` when posting messages to stop Slack from crawling a link") and [escaping text](https://docs.slack.dev/messaging/formatting-message-text#escaping), read 2026-12-16.
- The author's team: the mentions of the run had a `team` field, which the `app_mention` page does not show or define. For a shared channel, [Slack Connect](https://docs.slack.dev/apis/slack-connect#data) says the outer `team_id` is the workspace the message came from, and also that it is the first of the users who installed the app; those differ for an outside author. No shared channel was tried.
- The measured run of 2026-12-16, in the spike: a mention in a thread carries its parent's `ts`; one message gave one event, also when edited; an event not acknowledged came again after about 3 seconds, 1 minute and 5 minutes with the same event id and a new envelope id; the app's own messages gave no event. A mention sent while the listener was frozen for 2 min 42 s came 6 min 8 s after it was sent, by the last retry. One sent in a ten-minute freeze had not come two minutes after it ended; the app was reinstalled during that freeze, so this waits for a repeat. Both were freezes of the listener, not sleeps of the Mac.

## Consequences

- Each person sets up an app once per Mac, by hand, in about five steps.
- The bot hears mentions only while the Mac is awake and online. One sent in a gap of a few minutes can still come, minutes late, by Slack's retries. One sent in a longer gap seems to be lost (one run, waiting for a repeat). Reading it afterwards needs a history scope, which amends this ADR and is the owner's choice.
- Everyone in the channel where an allowed person asked reads the answer, so the asker picks who reads it. The owner does not pick the channels: mentioning the app where it is not a member can invite it there. The secret check looks for keys, not for what is private to the owner.
- A person on the list works with the owner's access, through the bot's permission mode. Adding someone is trusting them with that.

## Limits

The fence and the line about memory are instructions to a model, not a sandbox: a bot that follows text it should not can still act within its permission mode. The text also stays in the agent's own transcript of the Home chat, which Mesa does not edit. What Mesa enforces by itself is who can ask, where an answer goes, that an answer is not crawled and pings nobody, and that the bot never holds the token. A link in an answer can still carry data out if a person clicks it.
