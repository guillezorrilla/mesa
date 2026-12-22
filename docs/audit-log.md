# The Audit log

What a company can collect of the work done in Mesa: one JSON object a line, for each kept Receipt, each session's start and end, each usage reading and each event. The decision and its reasons are in [ADR-0044](adr/0044-audit-log-lines-chained-by-hash.md).

- `mesa audit export --to <dir> --json` appends what is new to `<dir>/audit-YYYY-MM-DD.jsonl` and prints `{written, cursor}`. Anyone can, for any profile, with or without a managed config. Each folder has a log of its own. What was written stays written: files that were moved away are not made again, and another folder gets everything.
- With `audit.sink` in the [managed config](spikes/managed-config.md), the scheduler sends the same lines each hour, from the profiles in `audit.profiles` and no other. `mesa audit status --json` prints `{sink, managed, lastSent, pending, lastError}`, with `profiles`, `sends` (whether this profile is one of them), `profileHere` (whether any profile on this Mac is) and `scheduler`.

## A line

Version 1. The fields come in this order, and one with no value is left out.

| Field | Meaning |
| --- | --- |
| `v` | The version of this form, `1` |
| `log` | The id of the log the line is in, a random UUID. One Mac and profile has one log for each place it writes to |
| `seq` | The line's number in its log, from 1, with no gap |
| `prev` | The SHA-256, in hex, of the line before: its exact bytes, without the newline. Empty in line 1 |
| `id` | The same for the same thing each time, so a line that arrives twice is known |
| `kind` | `receipt`, `session`, `usage` or `event` |
| `at` | When it happened, ISO 8601 in UTC |
| `logged` | When the line was made |
| `profile`, `project` | The Mesa profile, and the project when there is one |
| `org`, `person` | `org.id` and `org.person` of the managed config when the line was made. A variable the device management did not fill in names nobody |
| `mac` | `audit.mac` of the managed config, else a random name this Mac keeps in `~/.mesa/mac-id`. It is not the id of the anonymous install count |
| `app` | Mesa's version |
| `action` | What was done, from the lists below |
| `target` | The id or name of what it was done to |
| `result` | `ok`, `refused` or `failed` |
| `reason` | The managed key or a code; never a sentence |
| `data` | What else the kind has, below |

A reader must leave out a field or an action it does not know. New optional fields and new actions keep the version. `v` rises only when a field changes its meaning or goes.

A line is about 500 bytes. A text in it is at most 400 characters.

### `receipt`

`action` is `receipt.<kind>` (docs/receipts.md) and `target` the Receipt's id. `data` has the Receipt's `type`, `status`, `session`, `actor`, `agent`, `org`, `person`, `costUsd`, its `decisions` with their probabilities and confidence, `dangerousFlags`, `sandboxOverride`, `override`, `via`, and counts such as `files`, `turns` and `bytes`. `command` is the command's name and its flags, each value as `***`.

It is not the whole frontmatter, on purpose: a title, a rationale, a path, an error's message and what stood in the command are words someone wrote. A decision an agent saved has its options as `option-1`, `option-2`, with the odds they had.

A Receipt that is changed after its line was written gives another line with the same `target`, so an edit shows.

### `session`

`session.started` and `session.ended`, with the session's id as `target`. `data` has `type`, `agent`, `model`, `mode`, `effort`, `permissionMode`, `view`, `parent`, `checkout` (the home folder as `~`), `branch`, `started`, `ended`, `org` and `person`. Its name and its goal are not there. The branch's name and the checkout's path are: a person or an agent chose them, and a branch made from a ticket is named after its title.

### `usage`

`usage.read`, with the session's id as `target`. `data` has `reading`, `agent`, `model`, `tier`, `tokens`, `estimatedCostUsd` (list prices, not a bill), `org` and `person`. An agent may say more about the same message later; of the lines with one `reading`, the last counts.

### `event`

| Action | When |
| --- | --- |
| `log.started` | The first line of each log. `reason` is `new`, `place_changed` (another sink, profile or project list) or `record_lost` (Mesa's own record of what it wrote is gone or does not read). `data.before` is the `log`, `seq` and `hash` of the last line of the log it follows, when that is known |
| `log.alive` | Once a day when there was nothing else to send, so that a silence means something |
| `log.failing`, `log.caught_up` | Sending stopped working, with a code as its `reason`; it works again |
| `log.unreadable` | A record that does not read, so that spoiling a file is seen |
| `log.dropped` | The file of events on the Mac grew too large and its older half went; `data.events` is how many, those sent before among them |
| `library.joined`, `library.left` | A profile joined a Company library or left it, its repository as `target` |
| `library.role_given`, `library.role_confirmed`, `library.role_taken`, `library.owner_changed`, `library.key_accepted` | What the person at this Mac made of the library's people. `target` is the login at the host; `data` has its lasting `id`, and `role` and `parts`, or the `code` of the key |
| `library.proposed`, `library.sent_back` | The person at this Mac sent a change, or sent one back. `target` is `proposal-<n>`; `data.items` names the Skills |
| `library.version_approved`, `library.version_taken_back` | The person at this Mac signed the version `approved-<n>`. `data` has the `proposal` and `items`, or the `item` and the version it goes back `to` |
| `library.version_used`, `library.version_refused` | This Mac uses the version `approved-<n>` from now on, or refused it, or the change of roles `roles-<n>` |
| `config.*`, `agent.refused`, `action.refused`, `share.*`, `signin.*` | Reserved for what the managed config, sharing and sign-in write. `ACTIONS` in `rust/mesa-core/src/audit/event.rs` is the list |

## What is never in a line

A prompt, a goal, a reply, a session's name, a note, a title, a file's content, a transcript, a key and a share link. Each kind names the fields it takes, and every text is then cleaned again of the profile's keys, of the shapes of keys the Guardrail knows, and of the key in a share link.

## Which records are sent

- Only those of a profile `audit.profiles` names, also when two profiles share a vault: a Receipt says which profile it is of. `audit.projects` narrows it to records of those projects; a record of no project is then not sent. An event with no project is about the profile itself and is sent.
- **All of a listed profile's records, also those from before the company's file came.** Someone who used a profile named `work` before has that history sent.
- With no such profile on the Mac nothing is sent, and `mesa doctor` and `mesa audit status` say so.
- While the managed config cannot be used nothing is sent. What waits is sent once it can.

## Where it goes

| `audit.sink` | What Mesa does |
| --- | --- |
| `{dir}` | Appends to `<dir>/<mac>-<start of the log's id>/audit-YYYY-MM-DD.jsonl`, the day being the one it was written on. `dir` itself must be there: Mesa does not make it, as a share that is not mounted would become a folder on the Mac |
| `{url, tokenKey}` | POSTs up to 1000 lines as `application/x-ndjson`, gzipped, with `Authorization: Bearer <token>`. Only a 2xx is an arrival; it follows no redirect |

The token is in the person's login Keychain, as the password of service `mesa.audit` and account `<tokenKey>`. `mesa audit key` puts it there. The token should be able to write and nothing else, as the person can read it.

A batch that did not arrive is sent again with the same bytes and the same `Idempotency-Key`, after 1, 2, 4 minutes and so on up to an hour. A server that took a batch and could not say so gets it twice: keep one of each `log` and `seq`.

A listed profile's scheduler cannot be uninstalled. Mesa does not install it by itself: `mesa automations install` does, and `mesa doctor` warns while it is not there, or when records have waited more than a day.

## What the log cannot prove

Mesa runs as the person, on a Mac the person uses. So:

- They can stop the log, or change or delete a record before it is sent: hourly, not at once. Mesa sends what it finds.
- They can write lines of their own, true or not, with the token on the Mac. A right chain proves that lines were not changed after they were made, not that what they say is true. `person` is who the managed config names, not who sat at the keyboard.
- They can start a new log, which looks like a new Mac's. Its first line says so when Mesa made it.
- They can run an agent without Mesa. None of that is here.

What the company received cannot be changed from that Mac, if the token can only add. The number and the hash show a line that was changed, removed or put in afterwards, and `log.alive` makes a Mac that went silent stand out. The company has to look for that: Mesa cannot report its own absence.
