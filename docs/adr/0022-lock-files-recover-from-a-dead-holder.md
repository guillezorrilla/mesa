# ADR-0022: Lock files name their holder and recover from a dead one

Status: accepted
Date: 2026-10-05

## Context

Mesa serialises read-change-write updates of its state files across processes with lock files: a session record's `<id>.lock`, the vault's `.mesa/lock`, and the registry, inbox, usage, automations, prompts, PR events and output-log locks beside their files. Several Mesa processes write them at once: the app, the CLI, and the agent hooks Claude Code and Codex run.

The idempotency audit behind epic #630 found that a lock file held only a random token (`lib/lock-file.ts`), so nothing could tell whether its holder still ran. A hook that Claude Code kills at its timeout while it holds `<id>.lock` leaves every later write to that session failing with `locked`, and a killed vault writer blocks the whole vault, until a person deletes the file. `vault/vault-lock.ts` carried the same policy a second time, with its own async retry loop, and both said "no stale takeover (it races)".

## Decision

- `lib/lock-file.ts` is the one owner of lock files. It exports `withLockSync` and `withLock` (async, waiting with the injected `sleep`); `vault/vault-lock.ts` and every store call them and keep no retry loop of their own.
- A lock file is created whole (`createFileAtomic`) and holds its holder's `{pid, startedAt, token}`: the pid from the injected `processId`, the time from the injected clock. Only the holder whose token it holds removes it.
- When the create finds a lock, its holder's pid is checked with the injected `processAlive`. A live holder blocks, as before. A dead holder is taken over by renaming the new holder's record over the file (`writeFileAtomic`).
- Two contenders may find the same dead holder. Only the one that creates the claim file `<lock>.<dead token>` may replace it, and under the claim it reads the lock again and replaces it only if it still holds that dead token; the claim is removed straight after. So a contender that read the dead holder late finds the new holder's token and waits, and one owner remains.
- A lock file that does not read as a holder record (an older Mesa's bare token) is treated as live: it is never taken over, and the `locked` error still names the file to delete.

## Evidence

- `packages/core/src/lib/lock-file.test.ts`: a live holder blocks and keeps its file; a dead holder is taken over, the file records the new holder, and it is removed after; two contenders on one dead lock, the second reading the dead holder before the first takes over, enter one at a time.
- Removing the re-read under the claim, or the `processAlive` check, fails those tests.
- `packages/core/src/vault/notes.test.ts` keeps its held-lock test: a lock file that is not a holder record still times out as `locked`.

## Consequences

- Every store that locks takes `LockDeps` (`processId`, `processAlive`, `clock`), which `MesaDeps` already satisfies; tests pass `lockDeps()` from `@mesa/core/testing`.
- A crashed holder no longer needs a person; a pid reused by an unrelated live process keeps the lock blocked, the safe side.
- A contender killed while it holds a claim (one read and one rename) leaves that dead lock to be deleted by hand, as every lock was before.
- The lock stamps `startedAt` with the injected clock, one more read of it per lock taken.

## Amendment, 2026-10-05: one read-change-write helper

The same read, change, write under `<file>.lock` was written by hand in each store, and `setYamlPath` (`mesa config set`, onboarding, `mesa.yaml` overrides) took no lock, so concurrent app and CLI edits lost one.

- State files change through `changeJson` (`lib/json-file.ts`) and `changeYaml` or `setYamlPath` (`lib/yaml-file.ts`), which hold `<file>.lock` through `withFileLock`. A session record's lock is therefore `<id>.json.lock`.
- `withLockSync` outside `lib/` guards only critical sections that are not one file's read-change-write: the session dependency lock (`sessions/start/dependencies.ts`), the output-log cut, and the inbox delivery claim.
- Evidence: `packages/core/src/profile/config.test.ts` runs a second `config set` in its own process while the first holds the lock; both keys survive, and without the lock in `setYamlPath` the second key is lost.

## Amendment, 2026-12-23: a waiter writes nothing, a read takes no lock

Evidence: 370 hung `mesa bots list` calls, each waiting on `usage.json.lock` or `tasks.json.lock`. Every try, 5 ms apart, wrote a temp file, synced it to the disk and linked it, only to find the lock there.

- A waiter looks for the lock file first, and writes one only when there is none. The pause between looks grows from 5 to 50 ms; the whole wait is as long as before.
- A lock file is no longer synced to the disk: it says something only while its process lives. The file it guards still is. After a power loss a lock may be left empty: one a minute old is taken over as a dead holder's.
- A command that only reads waits for no lock. What it could save on the way (a settled task, the refreshed usage ledger, a session's observed state) it saves only when the lock is free, and the next one saves it otherwise. `mesa bots list` saves nothing at all.
- The lock file's name, its content and the takeover of a dead holder are as they were, so an older Mesa and this one keep each other out.
- `mesa serve` removes the temp files a killed write left (`.<name>.<uuid>.tmp`) once they are a day old, from the profile's folder, its sessions' and the one above.
- Evidence: `waiting_for_a_live_holder_writes_nothing` and `many_at_one_lock_are_in_it_one_at_a_time_and_a_dead_holder_holds_none_back` in `rust/mesa-core/src/shared/state.rs`; `a_list_of_the_bots_takes_no_lock_and_changes_no_file` in `rust/mesa-cli/tests/app_bot_usage.rs`.
