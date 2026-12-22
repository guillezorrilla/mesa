# ADR-0044: The Audit log is one JSON object a line, each chained to the one before

Status: accepted
Date: 2026-12-22

## Context

A company that lets its people run agents asks what was done, by whom and at what cost (#1384, epic #1378). Mesa has the records: Receipts, session records, the usage ledger. They are files the person can edit, full of what people and agents wrote. Files a company has collected are read for years, so the form of a line is hard to change later.

## Decision

- One line is one JSON object with a version, described in [docs/audit-log.md](../audit-log.md). Every kind has the same outer fields: who, which Mac, what, to what, result, reason. What differs is in `data`.
- Lines are numbered without a gap and each holds the SHA-256 of the exact bytes of the one before. The hash is of the bytes, not of a canonical JSON, so any tool can check it.
- A log belongs to one Mac, one profile and one place. The company's sink and each folder a person exports to have their own, so an export by hand never makes the sink skip a line. A new place, a lost record or an emptied folder starts a new log, whose first line says why and names the last line of the one before.
- A batch is made once and kept whole until it arrived. A retry sends the same bytes; it never makes others with the same numbers.
- `org` and `person` of a line are what the managed config says as the line is made. The stamp in the record is in `data`, so an edited record blames nobody.
- A line holds what is named for its kind and nothing else, not a record with fields taken out. Texts are Mesa's own words, ids and names. This is narrower than the Receipt's frontmatter that #1384 first asked for: titles, rationales and commands hold what people wrote.
- One function writes events, `audit::event::note`. It keeps them in the profile whether or not a company collects them, and never fails its caller.
- Mesa sends the whole history of a listed profile, and never installs the scheduler by itself.

## Consequences

- The chain shows a change after the fact. It is no proof against the person who runs Mesa, who can stop the log or write a false line before it is sent; signing with a key on the same Mac would not change that. The page says so.
- Losing Mesa's own record of what it sent sends everything again under a new log: repeated lines rather than missing ones.
- A Receipt touched by a tool that rewrites notes gives a second line.
- A new optional field or action costs nothing; a changed meaning needs version 2 and a reader for both.
- OpenTelemetry and OCSF stay possible as another writer over the same entries.
