# Slack Socket Mode: what a mention does when nobody is listening

Date: 2026-12-15. Issue #1312, epic #1311, decision [ADR-0040](../adr/0040-slack-asks-over-socket-mode.md). Status: draft, the run is not measured yet.

## Question

Slack's docs (docs.slack.dev, read 2026-12-14 and 2026-12-15) describe the socket but leave open what #1418 and #1421 rest on: the shape of a mention in a thread, what an edit does, how long Slack waits for an acknowledgement, and what becomes of a mention sent while the Mac sleeps.

## Setup

A free test workspace, a Slack app made from the manifest in #1418 (`app_mentions:read`, `chat:write`, the `app_mention` event, Socket Mode on) and one test channel with the bot invited. A throwaway script, not merged, opens one connection, acknowledges every envelope unless told to hold it, and logs each with its time. All messages are invented, and ids are left out here.

## A mention in a channel

What arrives, and how soon?

- **Docs:** an `events_api` envelope whose event has `type`, `user`, `text`, `ts`, `channel` and `event_ts`; the examples have no `thread_ts`.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** the mention record of #1418 part 2.

## A mention inside a thread

Does `app_mention` fire, and does it carry the parent in `thread_ts`?

- **Docs:** not said; no example is in a thread.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** the thread parent of #1421 part 2, the event's `thread_ts` when present, else its `ts`.

## An edited mention

Does an edit send a second `app_mention`, with the same event id or a new one? Does an edit that adds the mention send a first one?

- **Docs:** not said.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** dropping repeats by event id in #1418 part 2, which does not catch a new id for the same message.

## An envelope left unacknowledged

How long does Slack wait, how often does it retry, and what stays the same in a retry?

- **Docs:** an event must be acknowledged "so that Slack knows whether to retry". Times are given for HTTP only: a failure after 3 seconds, then retries nearly at once, after 1 minute and after 5 minutes.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** acknowledging before the work, and the repeat check, in #1418 part 2.

## A mention sent while the Mac sleeps for ten minutes

Is it delivered on reconnect, late, or lost?

- **Docs:** not said. If the HTTP retries hold for a socket, the last is about 6 minutes after the mention.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** whether a catch-up issue is needed, and #1418's out-of-scope line.

## A mention sent while the Mac sleeps for two hours

Is it delivered on reconnect, late, or lost?

- **Docs:** not said.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** the same.

## Where the docs already disagree with the issues

Read 2026-12-15; none of these needs the run.

- **The private note may not show.** #1418 part 3 posts an ephemeral note to a stranger "in the thread". [`chat.postEphemeral`](https://docs.slack.dev/reference/methods/chat.postEphemeral): "Ephemeral messages in threads are only shown if there is already an active thread." A refused mention at the top of a channel has no thread, so its note must go to the channel, without `thread_ts`. The person must also be active in Slack at that time.
- **The history limit does not apply to the person's own app.** #1311 and #1421 say reading a thread is limited to 1 request a minute and 15 messages. [`conversations.replies`](https://docs.slack.dev/reference/methods/conversations.replies#non-marketplace-rate-limits) sets that for unlisted apps "installed outside their own org"; internal apps keep 50 or more a minute and 1,000 messages. An app made from the manifest and installed in its own workspace reads as internal. The decision not to read threads stands on its scope (ADR-0040), not on this limit, but a catch-up would not be held to it either.

## Outcome

Not measured yet.
