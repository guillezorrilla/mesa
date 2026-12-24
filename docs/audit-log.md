# The Audit log

What a company can collect of the work done in Mesa: one JSON object a line, for each kept Receipt, each session's start and end, each usage reading and each event. The decision and its reasons are in [ADR-0044](adr/0044-audit-log-lines-chained-by-hash.md).

- `mesa audit export --to <dir> --json` appends what is new to `<dir>/audit-YYYY-MM-DD.jsonl` and prints `{written, cursor}`. Anyone can, for any profile, with or without a managed config. Each folder has a log of its own. What was written stays written: files that were moved away are not made again, and another folder gets everything.
- With `audit.sink` in the [managed config](spikes/managed-config.md), the scheduler sends the same lines each hour, from the profiles in `audit.profiles` and no other. `mesa audit status --json` prints `{sink, managed, lastSent, pending, held, lastError}`, with `profiles`, `sends` (whether this profile is one of them), `profileHere` (whether any profile on this Mac is) and `scheduler`.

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
| `org`, `person` | `org.id` and `org.person` of the managed config when the line was made. While a person is signed in with the company ([company-sign-in.md](company-sign-in.md)), `person` is `<issuer>#<id>` of theirs. A variable the device management did not fill in names nobody |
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
| `log.test` | Someone tried the place from the guide that sets Mesa up for a company ([company-setup.md](company-setup.md)). It is the only line of its own log |
| `log.alive` | Once a day when there was nothing else to send, so that a silence means something |
| `log.failing`, `log.caught_up` | Sending stopped working, with a code as its `reason`; it works again |
| `log.unreadable` | A record that does not read, so that spoiling a file is seen |
| `log.dropped` | The file of events on the Mac grew too large and its older half went; `data.events` is how many, those sent before among them |
| `config.read`, `config.changed`, `config.invalid`, `config.removed` | The scheduler saw the managed config for the first time or usable again, changed, not usable, or gone. `data.keys`, or `data.added`, `data.changed` and `data.removed`, are names of keys, never a value; `data.why` is Mesa's own sentence of what is wrong |
| `agent.refused`, `action.refused` | The rules refused an agent or a flag, or something else a person or an agent asked for, a change of a managed setting included. `target` is the agent or the command, `data.command` the command, `reason` the managed key. The same refusal again within an hour gives no line |
| `share.made`, `share.updated`, `share.removed` | A session was shared. `target` is the session; `data` has `store` (`mesa` or `own`), `audience` (`link`, or `company` for its people alone), `turns`, `files`, `bytes` and `expiresAt`. Not the share's id, link or key |
| `library.joined`, `library.left` | A profile joined a Company library or left it, its repository as `target` |
| `library.adoption_proposed` | Someone asked their team to make a repository the Company library, with the pull request's `number` |
| `library.moved` | Someone copied the library to another host, its new repository as `target` and the old one as `from` |
| `library.access_given`, `library.access_ended`, `library.person_invited` | Someone changed who may open the library's repository, the `target`; nobody's name or address. `data.sure` is false when they may still get in. `data.only` is `invitation` when their invitation ended and GitHub then refused the rest |
| `library.role_given`, `library.role_confirmed`, `library.role_taken`, `library.owner_changed`, `library.key_accepted` | What the person at this Mac made of the library's people. `target` is the login at the host; `data` has its lasting `id`, and `role` and `parts`, or the `code` of the key |
| `library.proposed`, `library.sent_back` | The person at this Mac sent a change, or sent one back. `target` is `proposal-<n>`; `data.items` has the path of each Skill, bot or note |
| `library.version_approved`, `library.version_taken_back` | The person at this Mac signed the version `approved-<n>`. `data` has the `proposal` and `items`, or the `item` and the version it goes back `to` |
| `library.bot_installed`, `library.bot_improved` | A company bot was installed here, or took a change. `target` is its name in the library; `data` has the kinds of the changed `parts` and whether it changed by `itself` or by the `person`'s yes, never a text |
| `library.version_used`, `library.version_refused` | This Mac uses the version `approved-<n>` from now on, or refused it, or the change of roles `roles-<n>` |
| `project.moved_in`, `project.moved_out` | A person moved a project into this profile from another one on the Mac, or out of it. `target` is the project; `data.heldSessions` and `data.heldReceipts` are how many records of the whole move are held back |
| `machine.added`, `machine.removed` | A person added a machine to this Mac's list or took one off (Mesa on another computer, over SSH). `target` is its name in Mesa, never its address. The rules of the managed config and this log do not cover work on it |
| `machine.created`, `machine.deleted` | A person had Mesa make a machine at Google, Amazon or Microsoft, or delete it there (ADR-0058, ADR-0060). `target` is its name in Mesa, never its project or its account |
| `machine.vault_sent` | A person copied every note of this Mac's vault to a machine. `target` is the machine's name in Mesa |
| `machine.moved_to`, `machine.move_undone` | A person copied projects, sessions, bots, Automations or settings of this Mac to a machine, or removed that copy there. `target` is the machine's name in Mesa |
| `records.included` | The person let the records that were held back in. `data.sessions` and `data.receipts` are how many |
| `signin.in` | A person signed in with the company's provider. `target` is `<issuer>#<id>`, as in `person`; `data` has the `provider`, the `company` and the `email` address, which is in no other line of a sign-in |
| `signin.out` | The sign-in is gone. `reason` is `asked`, or why the hourly check ended it: `invalid_grant`, `admin_policy_enforced`, `no_company`, `company`, `another_person` |
| `signin.refused` | A sign-in kept nobody. `reason` is the check that failed or the provider's code |
| `signin.locked` | Something did not start for want of a sign-in. `target` is the command and `reason` why: `nobody`, `company`, `provider_changed`, `grace_over`, `clock_moved_back`, `keychain`. The same again within an hour gives no line |

## What is never in a line

A prompt, a goal, a reply, a session's name, a note, a title, a file's content, a transcript, a key and a share link. Each kind names the fields it takes, and every text is then cleaned again of the profile's keys, of the shapes of keys the Guardrail knows, and of the key in a share link.

## Which records are sent

- Only those of a profile `audit.profiles` names, also when two profiles share a vault: a Receipt says which profile it is of. `audit.projects` narrows it to records of those projects; a record of no project is then not sent. An event with no project is about the profile itself and is sent.
- **All of a listed profile's records, also those from before the company's file came.** Someone who used a profile named `work` before has that history sent.
- **Not the records that came with projects moved from another profile** (`mesa profile move`, [ADR-0047](adr/0047-move-projects-between-profiles.md)): what those sessions and Receipts say of the time before the move is held back, in an export too, and `held` counts it. The log says that the projects came. `mesa audit include` lets them in, on a person's yes, and they follow with the next numbers. What a moved session does after the move is sent.
- With no such profile on the Mac nothing is sent, and `mesa doctor` and `mesa audit status` say so.
- While the managed config cannot be used nothing is sent. What waits is sent once it can.

## Where it goes

| `audit.sink` | What Mesa does |
| --- | --- |
| `{dir}` | Appends to `<dir>/<mac>-<start of the log's id>/audit-YYYY-MM-DD.jsonl`, the day being the one it was written on. `dir` itself must be there: Mesa does not make it, as a share that is not mounted would become a folder on the Mac |
| `{url, tokenKey}` | POSTs up to 1000 lines as `application/x-ndjson`, gzipped, with `Authorization: Bearer <token>`. Only a 2xx is an arrival; it follows no redirect |
| `{kind: splunk, url, tokenKey}` | The same to Splunk's HTTP Event Collector. A `url` with no path gets `/services/collector/event`. Each line is the `event`, as a string, with `time`, `host`, `source: mesa` and `sourcetype: mesa:audit`; not gzipped. Mesa does not ask for indexer acknowledgement: a 200 counts |
| `{kind: datadog, url, tokenKey}` | The same to Datadog's log intake. `url` is the intake of your site, such as `https://http-intake.logs.datadoghq.eu`. Each line is the `message`, with `ddsource` and `service` `mesa`. Datadog dates it by its arrival, as it takes nothing over 18 hours old; the time it happened is `at` in the line |
| `{kind: s3, endpoint, bucket, region, prefix}`, or `kind: gcs` | PUTs each batch as a file of its own, `<prefix><mac>-<start of the log's id>/<number of its first line>.jsonl`, in AWS S3, R2, B2, MinIO or Google Cloud Storage. The key needs to put objects and nothing else. A key that can put can also write over: turn on versioning, or Object Lock, to keep what came first |

Splunk, Datadog, the buckets and the plain address were tested against fakes on this Mac made from the vendors' documents, and **none was tried against the real service**. Splunk's documents do not say whether its collector unpacks gzip, so Mesa sends it plain.

The token is in the person's login Keychain, as the password of service `mesa.audit` and account `<tokenKey>`. For a bucket it is the access key and its secret, under the bucket's own name. `mesa audit key` puts it there. The token should be able to write and nothing else, as the person can read it.

A batch that did not arrive is sent again with the same bytes and the same `Idempotency-Key`, after 1, 2, 4 minutes and so on up to an hour. A server that took a batch and could not say so gets it twice: keep one of each `log` and `seq`.

A listed profile's scheduler cannot be uninstalled. Mesa does not install it by itself: the person's Continue on the page that tells them about the record does ([company-people.md](company-people.md)), or `mesa automations install`, and `mesa doctor` warns while it is not there, or when records have waited more than a day.

## Checking what came

`mesa audit verify <folder> --json` reads every `.jsonl` file in a folder and the folders in it, on any Mac, and prints `{intact, first, problems, repeated, logs}`. `first` names the first line that is wrong: `what` is `changed`, `removed` or `put_in`, with its `log`, `seq`, `file` and `line`. It exits 1 when there is one. Lines may be in any order, and a batch that came twice is counted in `repeated` and is no fault.

- The hash of a line is in the next one, so nothing vouches for the last line of a log, nor shows that lines after it are missing. Compare `logs[].last` with the time you expect, or wait for the next line. When Mesa started a new log itself, its first line vouches for the end of the one before.
- When two lines that follow each other were both changed, the first is named.
- For Splunk or Datadog, write the `event` or `message` strings to a `.jsonl` file, one a line and unchanged.

## What the log cannot prove

Mesa runs as the person, on a Mac the person uses. So:

- They can stop the log, or change or delete a record before it is sent: hourly, not at once. Mesa sends what it finds.
- They can write lines of their own, true or not, with the token on the Mac. A right chain proves that lines were not changed after they were made, not that what they say is true. `person` is who signed in or whom the managed config names, not who sat at the keyboard.
- They can start a new log, which looks like a new Mac's. Its first line says so when Mesa made it.
- They can run an agent without Mesa. None of that is here.

What the company received cannot be changed from that Mac, if the token can only add. The number and the hash show a line that was changed, removed or put in afterwards, and `log.alive` makes a Mac that went silent stand out. The company has to look for that: Mesa cannot report its own absence.
