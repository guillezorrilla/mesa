# ADR-0030: The app sends its commands to one long-lived mesa serve

Status: accepted, amends ADR-0007; amended 2026-11-16 (the Command socket, ADR-0032) and 2026-12-23 (no process per call for a machine, ADR-0048)
Date: 2026-11-16

## Context

ADR-0007 has `run_mesa` spawn the CLI once per call. Each spawn of the bundled executable (ADR-0017) loads all of `@mesa/core` before it reads its argv: 0.17 CPU-s and 131 MB for `mesa --version`. A hook event, or the fallback poll (#895), fans out to about five calls in the renderer (`sessions.list`, `phone.push`, `notifications.claimDelivery`, `queue.list`, `sessions.chat`), so one look cost about 1.4 CPU-s in five processes of 130 to 250 MB, 0.85 s of it start-up. On the owner's Mac that was about 60 process starts and 17 CPU-s a minute when quiet, and about a core when sessions were busy (docs/spikes/app-efficiency.md, #1227).

`runCli` already turns an argv into `{code, stdout, stderr}` over injected deps (ADR-0008), and core reads no process globals, keeps no mutable module state, and writes nothing to stdout itself, so one process can run many calls, several at once.

## Decision

- `mesa serve` is the Command server. It reads one JSON request a line on stdin, `{"id","args","stdin"}`, runs it with `runCli` exactly as a spawn of `mesa <args>` would (no terminal, no one to ask, the request's stdin, the request's argv, its start time now), and writes one reply a line, `{"id","code","stdout","stderr"}`, when that call ends. Calls overlap and answer in any order; a line that is no request gets a reply with id null. It ends when stdin closes and every call has answered.
- `run_mesa` (`src-tauri/src/server.rs`) starts one `mesa serve` on its first call, with the same command, environment and `MESA_CLI` override a spawn uses, writes each call to it, and waits for the reply with that id. A call that never reached a server (it cannot start, or its stdin is closed) is spawned as before. A call in flight when the server exits fails with an error rather than being run again, since it may already have acted. The next call starts a new server. A server that ends without answering anything (a mesa without `serve`) is not started again, and every later call spawns.
- Everything else that runs the CLI keeps spawning: the agents' hooks, tmux's pane-died hook, the notification helper, the updater and the terminal's attach. (Amended by ADR-0032: such a start forwards its call to this server's Command socket when one answers.)

## Evidence

The same esbuild bundle of the CLI under Node 24, against the owner's profile (14 sessions, 46 board rows), 10 looks of `sessions --tree --full`, `queue list <id>` and `sessions --archived --full` (`docs/spikes/app-efficiency.md`, `bench.py`):

| | Processes | CPU (incl. children) | Peak RSS |
| --- | --- | --- | --- |
| A spawn per call | 30 | 16.3 s | 221 MB each |
| One `mesa serve` | 1 | 7.8 to 9.9 s | 288 to 304 MB, held |

What remains is mostly children: the Claude listing runs on every look over idle sessions (#1228).

## Consequences

- The app holds one more process for its life, about 300 MB at its peak, in place of five short ones a look of up to 250 MB each.
- A command that blocks its event loop delays the calls beside it; core's runner and file reads are asynchronous or short.
- A crash in one call's code that takes down the process fails the calls in flight with it; the next call starts a new server.
- After an update the server is the old executable until the app restarts, as every child of the app already was.

## Addendum, 2026-11-25: a stale server hands calls back

Evidence: testing the Cloud Logs setup in the dev app, `mesa logs projects` from a shell listed about 1600 projects while the app listed none and did not know `mesa logs envs`: its `mesa serve`, started before `pnpm build` rewrote the CLI and core, still ran the code it had loaded. The server now compares the build on disk (version.ts `currentBuild`, the same stamp the Command socket checks, ADR-0032) with the one it loaded before each call; once they differ it answers `{"id","here":true}` without running it, and the app spawns the call and starts a fresh server for the next one. A released app never differs, as its CLI ships inside it.

## Amendment, 2026-12-23: looks do not pile up

Evidence: the app asked for the bots at every session event and waited for no earlier answer, so while each took 40 s hundreds ran at once, and one the app gave up ran on in the server.

- The app's client has two ways to run a command. `call` runs it each time. `look`, for what is polled or read again at an event, has one running and one waiting for each command and arguments, shared by all who ask.
- A look is given up after 120 s (the sessions after 30 s, a read of every transcript after 10 min). Its request carries `"limitMs"`, three minutes more, and the server ends its process then: a look at the sessions also starts what was queued, setup script and all. A server that does not know the field ignores it.
- When `claude agents` does not answer in its 2 s, the sessions are shown from its last listing, up to 10 minutes old, and a hook since then counts for more. Such a look saves, ends and starts nothing.
- A failure that may pass (`internal`, `locked`) is not told while an earlier answer shows, until three looks in a row fail, and then once until one succeeds.
- `mesa serve` refreshes the usage ledger a minute after its start and every 15 minutes when there is a bot, in one process, as `mesa bots list` now shows the costs the ledger has.

- The server forgets a forwarded call when it ends: it kept each connection open, one file a call, and each process number, which it signalled when it closed. Case: `a_forwarded_call_leaves_no_file_open`.
- What a caller writes to a follow is written by a thread of its own, so a process that does not read holds up no other call.

Measured with a debug build, a ledger of 164 MB, 1500 sessions, three bots, an event every 100 ms and the disk busy, for two minutes. The first run was sent no more events once 8 calls ran, to spare the Mac:

| | Most calls at once | `bots list`, median | Written |
| --- | --- | --- | --- |
| Before | 8 after 0.9 s, the cap | 42.3 s | 831 MB by 9 calls |
| After | 3, no cap reached | 0.78 s | 165 MB by 236 calls, one refresh |
