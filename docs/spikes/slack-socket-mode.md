# Slack Socket Mode: what a mention does when nobody is listening

Date: 2026-12-15. Issue #1312, epic #1311, decision [ADR-0040](../adr/0040-slack-asks-over-socket-mode.md). Status: draft. Run on 2026-12-16 UTC; mentions sent while nobody listens are not measured yet.

## Question

Slack's docs (docs.slack.dev, read 2026-12-14 and 2026-12-15) describe the socket but leave open what #1418 and #1421 rest on: the shape of a mention in a thread, what an edit does, how long Slack waits for an acknowledgement, and what becomes of a mention sent while the Mac sleeps.

## Setup

A free test workspace, a Slack app made from the manifest in #1418 (`app_mentions:read`, `chat:write`, the `app_mention` event, Socket Mode on) and one test channel with the bot invited. A throwaway script, not merged, opens one connection, acknowledges every envelope unless told to hold it, and logs each with its time. All messages are invented, and ids are left out here. A person typed the mentions; times are UTC on 2026-12-16. The socket opened with `hello`, which gave an `approximate_connection_time` of 18,060 seconds, about five hours.

## A mention in a channel

What arrives, and how soon?

- **Docs:** an `events_api` envelope whose event has `type`, `user`, `text`, `ts`, `channel` and `event_ts`; the examples have no `thread_ts`.
- **Run:** a person mentioned the bot at the top of the channel.
- **Seen:** one `app_mention`, 0.3 s after the message's `ts`, with no `thread_ts`. The first delivery has `retry_attempt` 0.
- **Bears on:** the mention record of #1418 part 2.

## A mention inside a thread

Does `app_mention` fire, and does it carry the parent in `thread_ts`?

- **Docs:** not said; no example is in a thread.
- **Run:** a person replied in that message's thread with a mention.
- **Seen:** one `app_mention`, 0.4 s after its `ts`. Its `thread_ts` is the parent's `ts`, and it has `parent_user_id`.
- **Bears on:** the thread parent of #1421 part 2, which holds as written: the event's `thread_ts` when present, else its `ts`.

## An edited mention

Does an edit send a second `app_mention`, with the same event id or a new one? Does an edit that adds the mention send a first one?

- **Docs:** not said.
- **Run:** a person edited a message that already had the mention, then sent one without it and added the mention by an edit 12 s later (in a thread).
- **Seen:** the first edit: no event. The second: one `app_mention`, with an event id of its own, an `edited` field, and the `ts` and `event_time` of the original message, not of the edit.
- **Bears on:** the repeat check of #1418 part 2, which holds: one message gave one event in both cases. A person who corrects a question by an edit is not heard again, so the bot answers the first wording.

## An envelope left unacknowledged

How long does Slack wait, how often does it retry, and what stays the same in a retry?

- **Docs:** an event must be acknowledged "so that Slack knows whether to retry". Times are given for HTTP only: a failure after 3 seconds, then retries nearly at once, after 1 minute and after 5 minutes.
- **Run:** a person sent one mention in a thread at 05:51:09, and the script never acknowledged it.
- **Seen:** four deliveries of one event id, each with a new `envelope_id`:

  | Delivery | At | After the one before | `retry_attempt` | `retry_reason` |
  | --- | --- | --- | --- | --- |
  | first | 05:51:10.5 | | 0 | empty |
  | second | 05:51:13.5 | 3.0 s | 1 | `timeout` |
  | third | 05:52:16.9 | 63 s | 2 | `timeout` |
  | fourth | 05:57:20.5 | 5 min 4 s | 3 | `timeout` |

  So Slack waits about 3 seconds on a socket, as it does over HTTP, and the retries keep HTTP's times. The last one came on a new connection, as the first had closed in the freeze below: a retry is not tied to the socket that missed it. Whether a fifth delivery follows is not established.
- **Bears on:** acknowledging before the work, and the repeat check by event id and not by `envelope_id`, in #1418 part 2. Both hold.

## A mention the app itself writes

Does the app hear its own messages when they mention it?

- **Docs:** not said for a channel.
- **Run:** the script posted with the bot token (`chat.postMessage`) a mention in the channel and one in a thread, and edited one.
- **Seen:** no event for any of them. A mention written by another app was not tried.
- **Bears on:** #1418 part 3 ignores the bot's own messages and those with a `bot_id`. The first never arrive; the check stays for other apps.

## A mention sent while the listener is frozen

Is it delivered on reconnect, late, or lost?

- **Docs:** not said. If the HTTP retries hold for a socket, the last is about 6 minutes after the mention.
- **Run:** the owner replaced the ten-minute sleep of #1312 with a frozen listener. This was a freeze and not a sleep: the script's process was stopped (`SIGSTOP`) for 2 min 42 s, 05:54:18 to 05:57:00, while the Mac stayed awake and online.
- **Seen:** the result for a mention sent in that time is not measured yet. On waking, the old socket was closed (code 1006) and a new one said `hello` in under a second.
- **Bears on:** whether a catch-up issue is needed, and #1418's out-of-scope line.

## A mention sent while the Mac sleeps overnight

Is it delivered on reconnect, late, or lost?

- **Docs:** not said.
- **Run:** not measured yet.
- **Seen:** not measured yet.
- **Bears on:** the same.

## Where the docs already disagree with the issues

Read 2026-12-15; neither needs the run. Both were corrected in the issues on 2026-12-16.

- **The private note may not show.** #1418 part 3 posted an ephemeral note to a stranger "in the thread". [`chat.postEphemeral`](https://docs.slack.dev/reference/methods/chat.postEphemeral): "Ephemeral messages in threads are only shown if there is already an active thread." A refused mention at the top of a channel has no thread, so its note must go to the channel, without `thread_ts`. The person must also be active in Slack at that time.
- **The history limit does not apply to the person's own app.** #1311 and #1421 said reading a thread is limited to 1 request a minute and 15 messages. [`conversations.replies`](https://docs.slack.dev/reference/methods/conversations.replies#non-marketplace-rate-limits) sets that for unlisted apps "installed outside their own org"; internal apps keep 50 or more a minute and 1,000 messages. An app made from the manifest and installed in its own workspace reads as internal. The decision not to read threads stands on its scope (ADR-0040), not on this limit, but a catch-up would not be held to it either.

## Outcome

So far the run contradicts none of #1418 and #1421: a mention in a thread names its parent, one message gives one event, and an event not acknowledged in about 3 seconds comes again with the same event id. What happens to a mention sent while nobody listens is not measured yet, and with it whether a catch-up issue is needed.
