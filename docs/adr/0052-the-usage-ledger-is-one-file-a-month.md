# ADR-0052: The usage ledger is one file for each month

Status: accepted
Date: 2026-12-24

## Context

The usage ledger was one file, `usage.json`: every reading of every session, for all time (CONTEXT.md, Usage ledger). A refresh that found a few new readings wrote the whole file again, hundreds of megabytes, up to four times an hour. The rows are the only record of what sessions cost once an agent deletes its transcripts, so none may be lost.

## Decision

- **`usage/<year>-<month>.json` holds the rows of a month** (UTC, by the time of the reading), sorted by time, and `usage/stamps.json` the stamps of what was read. A write touches the months in which a row is new, changed or gone, and the stamps. A row read again that is as it was changes nothing.
- **`usage.json` is taken in whenever it is there**, by the first write, also one with nothing new. The months are written, then the stamps, then the folder is flushed, and `usage.json` goes last. Until then a read joins both by row id, so a takeover cut off at any point lost nothing and the next write finishes it.
- **An older Mesa beside this one** finds no `usage.json` and makes a new one from the transcripts there are. The next refresh takes that in the same way: a row both have counts once, with the `org` and `person` it had first.
- **One lock, as before**: `usage.json.lock`, which an older Mesa takes too. A read takes none. It reads `usage.json`, then the stamps, then the months, the opposite of the order they are written in, so it never has a stamp without its rows.
- **A removal is whole from its first step.** `usage/removing.json` names the sessions that go while their months are written, and a read leaves them out.

## Evidence

Measured on an Apple silicon Mac with an invented ledger of 420,000 rows over seven months (162 MB) and three new rows in the current month, `mesa usage --json` run three times in version 1.1.0 and in this one:

| | Written | Time |
| --- | --- | --- |
| 1.1.0 | 162.4 MB (`usage.json`) | 0.97 to 1.07 s |
| This one | 23.2 MB (the month) | 0.91 to 0.95 s |
| The takeover, once | 162.4 MB (seven months) | 2.2 s |

Both gave the same `mesa usage --json`. What cuts a write off, an older Mesa beside, and writers at once are the cases of `rust/mesa-core/src/usage/files/tests.rs`.

## Considered

- **Appending to one file**: the smallest write, but a row that is read again has to replace the old one, so the file needs a second pass now and then that writes all of it, and every read has to resolve what was appended. The short read of a week (`usage/recent.rs`) needs rows sorted by time. An older Mesa could not read the file and would replace it.
- **SQLite**: a new dependency and format for one file, and the same takeover.
- **Keeping `usage.json` as a copy**: an older Mesa would write all of it again and again, and each refresh would have to compare it.

## Consequences

- The current month is written again at each refresh with something new. A very busy month is still tens of megabytes.
- The takeover writes all rows once.
- An older Mesa shows only what it can read from transcripts, and a session it removes keeps its rows here. After going back to an older version for good, the months stay on the disk and it does not show them.
- A row whose time moves to another month is written there before it leaves its own, so for a moment it is in both files. A read counts it once.

## Amendment, 2026-12-26, Antigravity readings

Mesa 1.5.0 validates every row in a month and rejects the whole ledger if any source is unfamiliar. Keep Antigravity replies in `usage/<year>-<month>.antigravity.json` beside the existing file. Earlier versions skip the companion file. Both files share the ledger lock, removal marker and stamps. Readers combine the two in time order. The case `usage_prices_all_agents_from_one_catalog` checks both files and the combined report.
