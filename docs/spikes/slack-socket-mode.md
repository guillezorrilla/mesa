# Slack Socket Mode: what a mention does when nobody is listening

Date: 2026-12-15. Issue #1312, epic #1311, decision [ADR-0040](../adr/0040-slack-asks-over-socket-mode.md). Run on 2026-12-16 UTC.

## Question

Slack's docs (docs.slack.dev, read 2026-12-14 and 2026-12-15) describe the socket but leave open what #1418 and #1421 rest on: the shape of a mention in a thread, what an edit does, how long Slack waits for an acknowledgement, and what becomes of a mention sent while the Mac does not listen, as when it sleeps.

## Setup

A free test workspace, a Slack app made from the manifest in #1418 (`app_mentions:read`, `chat:write`, the `app_mention` event, Socket Mode on) and one test channel with the bot invited. A throwaway script, not merged, opens one connection, acknowledges every envelope unless told to hold it, and logs each with its time. All messages are invented, and ids are left out here. A person typed the mentions; times are UTC on 2026-12-16, the evening of 2026-12-15 for the owner. The script logs what arrives, so "no event" means nothing in its log after a message the person or the script sent; when a freeze began and when a message was sent into it come from the one who did it or from the message's `ts`. The socket opened with `hello`, which gave an `approximate_connection_time` of 18,060 seconds, about five hours.

## A mention in a channel

What arrives, and how soon?

- **Docs:** an `events_api` envelope whose event has `type`, `user`, `text`, `ts`, `channel` and `event_ts`; the examples have no `thread_ts`.
- **Run:** a person mentioned the bot at the top of the channel.
- **Seen:** one `app_mention`, 0.3 s after the message's `ts`, with no `thread_ts`. The event also had `user`, `team`, `client_msg_id` and `blocks`; the script logged that `team` was there, not its value, and the docs do not define it. The first delivery has `retry_attempt` 0.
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
- **Bears on:** the repeat check by event id and not by `envelope_id` in #1418 part 2, which holds, and its order: 3 seconds is time to save the mention before the acknowledgement, so one that dies in between is sent again. #1418 acknowledged first and was changed on 2026-12-16.

## A mention the app itself writes

Does the app hear its own messages when they mention it?

- **Docs:** not said for a channel.
- **Run:** the script posted with the bot token (`chat.postMessage`) a mention in the channel and one in a thread, and edited one.
- **Seen:** no event for any of them. A mention written by another app was not tried.
- **Bears on:** #1418 part 3 ignores the bot's own messages and those with a `bot_id`. The first never arrive; the check stays for other apps.

## A mention sent while the listener is frozen

Is it delivered on reconnect, late, or lost?

- **Docs:** not said. If the HTTP retries hold for a socket, the last is about 6 minutes after the mention.
- **Run:** the owner replaced the ten-minute sleep of #1312 with a frozen listener. This was a freeze and not a sleep: the script's process was stopped (`SIGSTOP`) for 2 min 42 s, 05:54:18 to 05:57:00 (the script's own clock, which ticks every 5 s, saw a gap of 164 s), while the Mac stayed awake and online. A person sent one mention at 05:54:40, 22 s into the freeze.
- **Seen:** late, not lost. On the thaw the old socket was closed (code 1006) and a new one said `hello` in about a second, but the mention did not come with it. It came once, at 06:00:48, on the new connection: 6 min 8 s after it was sent and 3 min 48 s after the thaw, with `retry_attempt` 3 and `retry_reason` `timeout`. The script never saw the three deliveries that number implies. So the retry schedule brought it, not the reconnect. The freeze was shorter than that schedule, so this says nothing about a longer gap; the next section does.
- **Bears on:** whether a catch-up issue is needed, and #1418's out-of-scope line.

## A mention sent in a freeze longer than the retries

Is it delivered on reconnect, late, or lost?

- **Docs:** not said.
- **Run:** the owner replaced the two-hour sleep of #1312 with a longer freeze, made twice. Again freezes and not sleeps.
  1. Frozen for 10 minutes, 06:02:08 to 06:12:08 (a gap of 603 s on the script's clock). The owner posted a mention at about 06:04, by their own word. They also installed the app again, to add `users:read`, at about 06:05, so this one alone proves nothing.
  2. The repeat, with no reinstall. A control mention arrived at once, at 06:15:32. Frozen for 500 s, 06:15:34 to 06:23:54 (a gap of 501 s on the script's clock). The owner posted a mention in the freeze and said so by 06:16:04, so Slack's last retry was due by about 06:22:15, still inside it.
- **Seen:** lost, both times, with the Delayed Events setting off. After the repeat a new connection said `hello` at 06:23:54.5, and by 06:24:54 nothing had come: not that mention, and not the one of 06:04.
- **Limit of the freezes:** A freeze is not a sleep in one way that matters: the Mac's network stays up, so Slack's side may hold the old socket open for a time, and when it gave up is not in the log (the script saw code 1006 only on the thaw). What Slack does with a mention when no socket is open at all was not isolated. #1418's five-minute sleep check covers a real sleep and wake.
- **Bears on:** #1418's out-of-scope line, and the catch-up issue, #1490.

## The Delayed Events setting

Does Slack keep a mention for longer when the app asks it to, over a socket too?

- **Docs:** an app setting, off by default: app settings, Event Subscriptions, Delayed Events. It makes Slack "follow those three retries with hourly retries for 24 hours" ([Events API](https://docs.slack.dev/apis/events-api#delayed-events-retry)). Without it Slack does not try to deliver an event more than two hours late. The Socket Mode page does not mention it. The [app manifest reference](https://docs.slack.dev/reference/app-manifest) has no field for it: `settings.event_subscriptions` lists `request_url`, `bot_events`, `user_events` and `metadata_subscriptions`. So Mesa's manifest cannot turn it on, and the person would do it by hand.
- **Run:** every run above had the setting at its default, off. With it on, the listener was frozen from 06:27:51 to 06:36:11 and a person sent one mention in that time.
- **Seen:** late, not lost. The mention, sent at 06:28:14, did not come with the reconnect: it had not come by 06:52:36, when the script was stopped. It came once, at 07:34:21, 66 min after it was sent, on a connection that a new run of the script had held idle since 06:56:55: `retry_attempt` 4, `retry_reason` `timeout`, a new `envelope_id`, and an event id the script had not seen before, as its first three deliveries were missed.
- **Limits:** one run. The 24 hours are from Slack's docs; only the first hourly retry was seen.
- **Bears on:** #1490, whose notice is now for a gap of more than 24 hours; the setup of #1421 part 3 and `mesa slack connect`, which tell the person to turn the setting on; and how long #1418 part 2 remembers an event id: 48 hours, so that a retry a day late is not taken for a new ask.

## Where the docs already disagree with the issues

Read 2026-12-15; neither needs the run. Both were corrected in the issues on 2026-12-16.

- **The private note may not show.** #1418 part 3 posted an ephemeral note to a stranger "in the thread". [`chat.postEphemeral`](https://docs.slack.dev/reference/methods/chat.postEphemeral): "Ephemeral messages in threads are only shown if there is already an active thread." A refused mention at the top of a channel has no thread, so its note must go to the channel, without `thread_ts`. The person must also be active in Slack at that time.
- **The history limit does not apply to the person's own app.** #1311 and #1421 said reading a thread is limited to 1 request a minute and 15 messages. [`conversations.replies`](https://docs.slack.dev/reference/methods/conversations.replies#non-marketplace-rate-limits) sets that for unlisted apps "installed outside their own org"; internal apps keep 50 or more a minute and 1,000 messages. An app made from the manifest and installed in its own workspace reads as internal. The decision not to read threads stands on its scope (ADR-0040), not on this limit, but a catch-up would not be held to it either.

## Names need a scope

With the two bot scopes of the run, `users.info` answered `missing_scope`, needing `users:read`, and `conversations.info` needed `channels:read` (`groups:read` for a private channel). #1418 and #1421 showed display and channel names. The owner chose on 2026-12-15 to add `users:read` and not `channels:read` (ADR-0040): a channel is shown as a link. The app got the new scope during the run, at about 06:05, and no call has used it yet.

## Outcome

- **With the Delayed Events setting off, its default, a mention is lost once the listener is away past Slack's last retry, about 6 minutes after it is sent.** Reconnecting brings nothing back. With the setting on, Slack retries each hour for 24 hours, by its docs; over a socket the first of those retries came 66 minutes after the mention was sent. Within that time it comes late, by the next retry.
- So #1490 joined the epic. The owner chose on 2026-12-15 to say in the Inbox that mentions may have been missed, and not to read them with a history scope, and on 2026-12-16 to have the setup ask for Delayed Events and the notice only after a gap of more than 24 hours.
- #1418 changed in one point by the run: it saves a mention before acknowledging it. The rest holds: a mention in a thread names its parent, one message gives one event, and an event not acknowledged in about 3 seconds comes again with the same event id.
- Not established: whether a fourth retry follows with the setting off, how long the hourly retries go on over a socket, what the event's `team` holds in a channel shared with another company, and what Slack does with a mention when no socket is open at all.
