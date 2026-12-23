# Spike: Mesa on a Linux machine with the Mac app over SSH

Date: 2026-12-23. Issue: #1322, epic #1321. **Part A only**: a Linux container on the Mac, a throwaway profile, invented content, no cloud and no account. Part B, on a real VM, has not started; what it must show is at the end. No code shipped. What is proposed here is for the owner to decide, and the ADR and the `CONTEXT.md` entry come with part B.

"The machine" is the Linux side; "the Mac" is where the app runs.

## Outcome

- **The CLI builds and runs on Linux unpatched.** Projects, sessions, terminals, vault, bots and automation ticks work.
- **Two Mac-only parts block the rest: the Keychain and launchd.** With a stand-in that keeps secrets in files, the commands that failed on the Keychain and were tried again worked.
- **The app works over SSH with no app change, in a debug build.** The Board lists the machine's sessions, and a terminal opens and takes typing. A `sessions` call takes 33 ms (median), and 80 ms with 40 ms of network delay added.
- **Live events do not cross.** The Board falls back to its poll: 26 s (median) with the window hidden. A small push over SSH brought it to 0.3 s.
- **After a lost network the app recovers, but for the rest of its run it uses a new SSH connection per call**, and nothing on screen says the machine is away.
- **The wrapper in the issue is unsafe.** `ssh <alias> mesa "$@"` lets the machine's shell run text from a goal. Only `mesa serve` should cross SSH, with calls on its stdin.
- **Company rules on the Mac do not reach the machine, and today nothing says so.** The owner decided that this is allowed and must be said (see Company rules).
- **Mesa itself is small:** about 16 MB for `mesa serve` and 5 MB for tmux. The agents' memory decides the VM's size, and that is part B.

## What it ran on

| | |
| --- | --- |
| Mac | Apple M4 Pro, macOS 27.2.1, tmux 3.7c |
| Machine | container on Docker Desktop: Ubuntu 24.04.5, kernel 7.0.14, arm64, tmux 3.4, systemd as its init, OpenSSH; 12 CPUs and 7.7 GB shared with Docker |
| Network | the machine's SSH port, published on loopback only; a slower network simulated with `tc qdisc add dev eth0 root netem delay 40ms` |
| Agent | a stand-in script named `claude` that echoes what it is sent; no real agent ran |

Only arm64 was built. A VM with an Intel or AMD processor needs an x86-64 build, which part B tries first.

```console
$ cargo build --release --locked -p mesa-cli     # in rust:1-bookworm, on main at 8edd4dd79
1 min 38 s, a 33 MB binary that needs only glibc
$ mesa --version && mesa doctor --json
```

## Linux run

These ran and did their work: `doctor`, `init`, `register --create`, `projects`, `open` (goal, `--general`, `--terminal`, `--worktree`), `sessions --json`, `send`, `stop`, `attach --print`, `resume --all`, `worktrees list`, `hooks install`, `git status`, `vault init|save|search|context|health`, `daily`, `backup create`, `usage`, `config set`, `automations add|list|status|tick`, `bots create|list`, `profile create|list`, `audit status|export`, `library status`, `diagnostics`.

The issue names `mesa projects add`. There is no such command: it is `mesa register <path> --create`.

A bot was created and listed. Its chat and its Heartbeat were not tried, since they need a real agent.

### What fails, and the file

| Command | What it says | Owner |
| --- | --- | --- |
| `phone status, pair, serve, unpair, push-test`, `slack connect, disconnect`, `decisions key list, remove`, `sources list, disconnect`, `sign-out`, `profile move` | `spawn /usr/bin/osascript ENOENT` | `shared/keychain.rs` |
| `automations install`, and the listener that `slack connect` installs | `spawn /bin/launchctl ENOENT` | `shared/launch_agent.rs` |
| `library key --new` | `no_touch_id`: "this Mac could not make a key behind Touch ID" | `library/signing/own_key.rs` |
| `browser external` | "did not answer within 5 s", which is wrong: `open` is not there | `sessions/input/browser_open.rs` |
| `vault open`, `obsidian manager` | `not_found`; `spawn open ENOENT` | `vault/obsidian.rs` |

The paths are under `rust/mesa-core/src/`.

These do not fail, but are wrong or silent on Linux. Those marked * are from reading the code only:

| What | Owner |
| --- | --- |
| After a reboot, `resume --all --interrupted` finds nothing (it asks macOS for the boot time). The app runs this at launch, so sessions do not come back by themselves. `resume --all` does bring them back. | `sessions/start/resume/command.rs` |
| The Managed config's path is a macOS one, so the machine reads as having no rules | `profile/managed/file.rs` |
| Notifications of a tick are `unavailable`; the notice is still in the Inbox | the notification helper |
| `doctor` says `brew install`, looks for `/Applications/Obsidian.app`, and does not mention the Keychain or launchd | `doctor` |
| * Push to the phone only when away: the idle probe fails, which reads as "at the desk", so these pushes are never sent | `phone/push.rs` |
| * Copy in a terminal's copy mode calls `pbcopy` | `sessions/window/tmux.rs` |
| * Claude's usage reads `~/.claude/.credentials.json` when there is no Keychain, which is right on Linux | `usage/claude_poll.rs` |
| * Worktrees are plain copies (no APFS clones) | `worktrees/create/carry.rs` |
| * `mesa update` knows only the macOS app, and `scripts/release/build.sh` builds only for macOS | `release/update.rs` |

Not settled: `sources connect` and `decisions key set` were tried only against a crude fake server, and its answers were refused.

## Command path

A debug app ran with its own `HOME` and profile, and `MESA_CLI` naming a wrapper. The Board listed the machine's sessions at once, and its first 56 calls were answered in 0.26 s.

**The wrapper must not be the one in the issue.** SSH joins its arguments into one line, and the shell on the machine splits it again. With `ssh <alias> mesa "$@"`, opening a session with the goal `two words; id` ran `id` on the machine. The measurements used a wrapper that quotes every word:

```sh
#!/bin/sh
q=
for a in "$@"; do q="$q '$(printf %s "$a" | sed "s/'/'\\\\''/g")'"; done
exec ssh <alias> "mesa$q"
```

20 calls of `mesa --json sessions` for each row, timed by a script that wrote them to one `mesa serve`, or started one process per call:

| Path | Median | Worst |
| --- | --- | --- |
| On the Mac, `mesa serve` | 84 ms | 226 ms |
| On the Mac, one process per call | 80 ms | 84 ms |
| SSH, `ssh <alias> mesa serve` | 33 ms | 171 ms, the first |
| SSH, one connection per call | 168 ms | 190 ms |
| SSH, one process per call over a shared connection (`ControlMaster`) | 51 ms | 168 ms |
| SSH with 40 ms delay, `mesa serve` | 80 ms | 684 ms, the first |
| SSH with 40 ms delay, one connection per call | 714 ms | 731 ms |
| SSH with 40 ms delay, shared connection | 172 ms | 185 ms |
| Inside the app, over `mesa serve` | 38 ms | 59 ms |
| Inside the app, with 40 ms delay | 89 ms | 256 ms |

The Mac and the machine held different sessions (8 live, and 13 rows with 6 live), so the rows on the Mac are not a like-for-like comparison. What the table shows is the cost of SSH: a kept `mesa serve` adds about one round trip, and a connection per call adds many.

**Profile.** The Mac's `MESA_PROFILE` does not cross SSH. The app was on one profile and the machine answered with its `default`. The machine's profile has to be part of the setting and be sent as `mesa --profile <name> serve`.

## Terminal

A session's terminal opened in the app and took typing: `you typed: hello over ssh from the app`. **The app did not change.** `mesa attach --print` gives the machine's own `tmux` arguments, so a small program named `tmux`, first on the `PATH` of the throwaway `HOME`, ran them through `ssh -tt`. The size of the pane followed the window.

| Typing to echo | Median | Worst |
| --- | --- | --- |
| Inside the app | 17 ms | 47 ms |
| A pty outside the app | 9 ms | 16 ms |
| The same with 40 ms delay | 51 ms | 61 ms |

Shipped, this is `ssh -tt` in front of the arguments in `src-tauri/src/terminal.rs`, with each word quoted.

## Live events

The app watches the Mac's own `~/.mesa/<profile>/sessions/events` (`src-tauri/src/events.rs`), so nothing tells it that a session on the machine changed. Time from a change on the machine (a hook event, `mesa hook claude`, run there) to the Board's next look, read from the wrapper's log:

| | Median | Worst |
| --- | --- | --- |
| Today, by the fallback poll, window hidden (5 changes) | 25.9 s | 27.3 s |
| A push over SSH | 0.32 s | 0.36 s |
| The same with 40 ms delay | 0.32 s | 0.36 s |

With the window in front the poll is every 10 s (from `useSessionEvents.ts`, not measured).

The push was a script on the machine that printed a line per change through a second SSH connection, and touched a file the app watches. **Proposed:** `mesa serve` watches the event folder itself and writes an event line on the stream it already has. That needs no second connection, and works the same on the Mac.

## When the connection drops

The app's own `server.rs` was run outside the window, with one `sessions` call every 3 s. SSH had `ServerAliveInterval 5` and `ServerAliveCountMax 3`. Packets were stopped with `tc qdisc add dev eth0 root netem loss 100%`, and connections refused with `systemctl stop ssh.socket ssh`.

| Case | Calls during it | After it |
| --- | --- | --- |
| Connection killed, network fine (in the app) | all answered, slowest 0.3 s | a new `mesa serve` by itself |
| No packets for 33 s | errors after 0.8 to 16.5 s: "mesa serve exited before it answered" | the first call after it worked; one connection per call from then on |
| No packets for 33 s, with `ConnectTimeout 5` | errors after 1.2 to 17.0 s | the same |
| Refused for 18 s | an error in under 0.1 s | the same |

- **It comes back, but slower.** A `mesa serve` that ends before it answers anything sets `broken` in `server.rs`, and from then on every call starts its own SSH until the app restarts: about 0.2 s a call here, and by the table above about 0.7 s with 40 ms delay. The rule is right for a broken binary and wrong for a network.
- **The screen does not say it.** In a headless run of the app's screens (each call its own SSH), the Board kept the old rows as if they were live, and one alert showed SSH's own words, "Connection closed by ... port ...". That alert was still there 13 s after the machine was back.
- **No call ran on the Mac.** What the app falls back to is the same program, so with a wrapper it is SSH again. The log of the wrapper and the server shows every call going to the machine or failing. The shipped version must keep this: a call for a machine has no path to the Mac's `mesa`.
- **A call in flight is not sent again** (from `server.rs`), so after a drop the app cannot tell whether an `open` or a `send` happened. It should look at the sessions again before it offers a retry.
- **A lost connection can leave the old `mesa serve` running on the machine.** The next one then said "no Command socket: another mesa serve answers on it". Setting `ClientAliveInterval` on the machine should end the old one sooner (not tried).
- **Sessions are not touched.** tmux and its sessions went on through every drop.

In one run the app's page stopped answering after a 45 s outage. The process was healthy and its main thread idle. The window was hidden, so macOS having suspended the page is the likely cause, but this was not proven. Part B should watch for it when the Mac wakes.

**Proposed.** For a machine, no `broken` and no process per call: keep one `mesa serve`, try again after 1, 2, 5, then every 15 s, and at once when the Mac wakes or its network changes. Use `ConnectTimeout 5`. Meanwhile the header says "Not connected to <machine>. Trying again.", the rows are greyed with the time they were last read, and actions are off.

## A release app

`MESA_CLI` works only in a debug build (ADR-0043). **Proposed** in its place: a setting on the Mac that names a machine by its SSH alias and its profile. The app then runs one fixed command and nothing else:

```text
/usr/bin/ssh -T -o ConnectTimeout=5 -o ServerAliveInterval=5 -o ServerAliveCountMax=3 <alias> mesa --profile <profile> serve
```

- The alias comes from the person's `~/.ssh/config`. Mesa never edits that file, and never holds a key or an address. An alias that starts with `-`, or has anything but letters, digits, `.`, `_` and `-`, is refused.
- Every call is JSON on stdin, so no text from a goal reaches a shell.
- It cannot name a program, so it does not reopen what ADR-0043 closed.
- The app and the machine compare versions when they connect, and say so when they differ.
- One window shows one machine or the Mac, chosen where the profile is chosen. A Board that mixes both is not proposed.

About 56 files of the app and 93 of the core say "this Mac". On a machine that is wrong: the Board offered to start "one small background job on this Mac". `CONTEXT.md` already uses "this machine" for the computer the app is on, so the new term needs its own words there.

Not tried, and needing a decision each: opening a file in the Mac's editor or in Finder, dropping a picture into a chat, the Browser panel on a port of the machine, and sign-ins that come back to a port on the machine while the browser is on the Mac.

## Listeners

systemd user services, tried for the scheduler. A timer runs `mesa automations tick` every 30 s:

```ini
[Service]
Type=oneshot
Environment=MESA_PROFILE=%i PATH=/usr/local/bin:/usr/bin:/bin
ExecStart=/usr/local/bin/mesa automations tick
KillMode=process
```

- **`KillMode=process` is required.** With systemd's default, a tick that opened a session was followed by systemd killing the tmux server and every session in it. With it they live on, but stay in the tick's own group. **Proposed** instead: tmux in a service of its own, that the ticks and SSH both use.
- **Lingering is required, and needs root once:** `sudo loginctl enable-linger <user>`. As the user it said "Access denied".
- **After a reboot with nobody logged in**, the timer ran by itself. tmux and its sessions were gone and their records stayed. **Proposed:** a service that runs `mesa resume --all --interrupted` at boot, once that command knows Linux's boot time.
- `mesa phone serve` started as a service with `Restart=on-failure` and ended by itself with "not paired", as it should. The Slack listener would have the same form and was not tried as a service.
- **Phone:** with the file store and a fake broker, `phone pair` gave its QR code. Pairing a real phone through the real broker was not tried. It is part B.

**Proposed:** `shared/launch_agent.rs` gets a second implementation that writes these units, so `automations install`, `slack connect` and `phone pair` stay the same commands.

## Secrets

**Proposed: one file per secret in `~/.mesa/secrets/`, the folder 0700 and the files 0600**, written to a temporary file and renamed, and refused when others can read them.

Tried with a stand-in for `osascript` that does this. `decisions key list`, `phone status`, `phone pair` (fake broker), `phone unpair`, `sources list`, `slack connect` (fake Slack; only its listener still failed, on launchd), `slack disconnect` and `profile move --dry-run` then worked. `stat` showed 700 and 600, and the files were gone after `slack disconnect` and `phone unpair`.

| Other place | Why not |
| --- | --- |
| Secret Service (GNOME Keyring, KWallet) | needs a session that someone unlocked; a server that reboots alone has none |
| The kernel's keyring | empty after a reboot |
| systemd credentials | made for services, not for a CLI that adds and removes secrets as a user |

These three were weighed from what they are, and not tried.

What files do not protect against: any program that runs as the same user, an agent included, can read them, and so can anyone with the VM's disk or a snapshot of it. The guide should say so, and ask for an encrypted disk and a user that only Mesa uses.

## Vault

The vault lives on the machine, and the Mac has a copy for Obsidian. Two ways were tried with a throwaway vault. Each looked every 5 s, over a shared SSH connection, while `mesa vault save note` ran on the machine five times:

| Way | Note readable on the Mac | One pass | An edit made on the Mac |
| --- | --- | --- | --- |
| git over SSH: commit on the machine, `git pull --ff-only` on the Mac | 1.5 to 2.1 s | 50 ms | kept; when both sides changed the note, the pull stops with an error |
| `rsync -a --delete` from the machine | 1.3 to 1.9 s | 17 ms | **lost without a word** at the next pass |
| A two-way file sync (Syncthing, Mutagen) | not tried | | both sides sync; needs one more program on both |
| A mount over SSH (sshfs) | not tried | | the same file; needs a macOS extension, and Obsidian has nothing when the network is away |

With a look every 5 s, a note can take a little over 5 s at worst.

**Proposed: git over SSH.** It never loses an edit, it keeps history, it needs nothing new on either side, and the repository stays on the machine, so no other service sees the vault. Mesa commits on the machine, and the app pulls when an event says that a note changed. Edits from the Mac, which need a push and an answer for conflicts, are a part of their own; until then the copy is for reading, and Mesa says so.

## Company rules

**Decided by the owner on 2026-12-23:** a Mac with a company's Managed config may use a machine, and Mesa does not refuse it. It is never silent: the app and the CLI say plainly, when a machine is added and in its status, that the company's rules on the Mac do not apply on the machine. Rules for Linux are not built in this version.

**What such a Mac does today:** its rules stop at the Mac. With a test file that allows only Codex, `mesa --json config` on the Mac answered `allowed: ["codex"]`, and the same command through the wrapper answered with no managed keys. Nothing said so.

What each part does on Linux, tried in the container with test files (`MESA_TEST_MANAGED_CONFIG`, debug build):

| Part | On Linux | Proposed |
| --- | --- | --- |
| Managed config | No file is found, so there are no rules, and nothing says so. Given a file, the rules hold: a forbidden agent is `managed_blocked`, locked settings stay locked, and a file others can write stops new work. | The notice below. |
| Company sign-in | When required, `open` stops with "the Keychain did not give Mesa your sign-in: unlock it", which nobody can do on Linux. The sign-in answers to a port on the machine while the browser is on the Mac (from ADR-0046, not tried). | Not required on a machine in this version. With the secret store, the message is reworded for Linux. |
| Activity record | It is written, and sending to a folder works. Sending to a web address fails on the Keychain: `audit status` shows the error, and what waits is kept. | Works with the secret store. The notice says that work on the machine is not in the company's record. |
| Company library | `library status` works. A signing key cannot be made (no Secure Enclave), so a machine cannot approve. Taking a company's library was not tried live. | A machine may take the library; approving stays on a Mac, and the error says that. |
| Moving projects to another profile | Fails on the Keychain, even with no secret to move. With the file store the dry run lists what goes. | Works with the secret store. The move itself is tried when that is built. |

The repo's own tests for these parts, with their fake Keychain, all pass on Linux: 165 tests in 14 files (`cargo test -p mesa-cli --test app_managed` and the like).

### The notice

Shown only when the Mac has a Managed config. "Lantern Cove" is the invented company of the tests.

| Where | Words |
| --- | --- |
| App, in the dialog that adds a machine, above its button | "Lantern Cove's rules do not apply on this machine. They hold on your Mac only. Sessions on the machine run without its allowed agents, its locked settings, its sign-in and its activity record." |
| App, in the machine's status and beside its name in the header while it is open | "Lantern Cove's rules do not apply here" |
| CLI, when a machine is added | the same words as the dialog, and `companyRules: "not_applied"` with `--json` |
| CLI, in the machine's status and in `doctor` on the Mac | "company rules: not applied on <machine>", as a warning |

It cannot be dismissed. It also appears for a machine that was added before the Managed config arrived.

Two questions for the owner: should adding a machine be written to the Mac's own activity record, and what should happen when the Mac's Managed config is invalid, which stops new work on the Mac?

## Memory, with Mesa idle

Read from `/proc/<pid>/smaps_rollup` and `VmRSS` for what stays running, `getrusage` for a tick, and `docker stats` for the container. 8 tmux windows held stand-in agents, so this is Mesa and not the agents.

| | Memory (RSS) |
| --- | --- |
| `mesa serve`, just started | 11 MB |
| `mesa serve`, after 300 looks at the Board | 16 MB |
| tmux server | 5 MB |
| One `automations tick`, while it runs | 18 MB at most, 0.02 s of CPU every 30 s |
| The whole container, with file cache | 107 MB |

`uptime` showed a load of 0.01. Mesa's binary takes 33 MB of disk. This does not say what VM is enough: an agent's own memory was not measured.

## Not tried: part B

- Claude Code, Codex and Antigravity installed and signed in on the machine, and one session with each.
- Memory and CPU with one, two and three sessions working; the smallest VM that holds three; whether 1 GB runs one.
- The Mac asleep for 10 minutes with a session working, and what the app shows on wake.
- A real network, an x86-64 build, a real phone, a bot's chat and Heartbeat.
- The guide's first page: how the VM was made and reached.

**What part B needs from the owner:** a VM that answers `ssh <alias>`, with Ubuntu 24.04, systemd, and `sudo` for the setup. To start, 2 CPUs, 4 GB of memory, no swap and 30 GB of disk, in a size that can be changed: 4 GB is a guess, since only the agents' memory decides it, and the same VM is then made smaller to find the limit. Only SSH is open. The `mesa` binary is built elsewhere and copied, not built on the VM.

## Issues to write

1. **Mesa runs on Linux.** Parts: release builds for x86-64 and arm64, and `mesa update` for them; the file secret store; systemd units behind `launch_agent.rs`, with tmux in its own service; the boot time, so that sessions come back after a reboot; `doctor` and the errors in Linux's words.
2. **The app and the CLI use a machine over SSH.** Parts: the machine setting with add, status and remove; one `mesa serve` over SSH with the retry rule and the "not connected" state; the terminal through `ssh -tt`; events on the `serve` stream; the company notice; "this Mac" in the texts, and the actions that only make sense on the Mac.
3. **The vault's copy on the Mac, and the guide.** Parts: git over SSH with a pull on each event; edits from the Mac, with conflicts; the guide's pages (create the VM, sign in the agents, disk and user, lingering).
