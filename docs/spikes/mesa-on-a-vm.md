# Spike: Mesa on a Linux machine with the Mac app over SSH

Date: 2026-12-23. Issue: #1322, epic #1321. Decision: ADR-0048. No code shipped. **Part A** was a Linux container on the Mac. **Part B** was a real VM in a cloud, for some hours, reached only over SSH. Both used a throwaway profile and invented content. What is marked "Proposed" is for the owner to decide.

"The machine" is the Linux side; "the Mac" is where the app runs.

## Outcome

- **All of Mesa can run on a Linux machine with the Mac app as its client over SSH.** The CLI builds and runs there unpatched, and a debug build of the app drove it with no change to its code: Board, sessions, and the terminal through a small stand-in for `tmux` on the Mac.
- **Work goes on while the Mac sleeps.** A 10 minute session finished on the VM with the Mac asleep (two short wakes of its own aside), and 7 s after the wake the row in the app showed it as finished. An old error stayed on the page for at least half a minute more.
- **Memory is not the limit it was feared to be.** Two sessions working and a third agent open took 891 MB, the whole VM included. One session did its task with only 960 MB, with little to spare.
- **Two Mac-only parts block the rest: the Keychain and launchd.** With parts made by hand for the spike, a stand-in that keeps secrets in files and systemd units, the phone, the scheduler and Slack's connect worked. Mesa as it is does none of these on Linux.
- **Claude Code and Antigravity sign in and run without a screen.** Codex was installed only.
- **Live events do not cross.** The Board falls back to its poll: 25 s (median). A small push over SSH brought it to 0.4 s.
- **After a lost network the app comes back, but can stay slow:** when a try to reconnect also fails, every call opens its own SSH connection until the app restarts, 1.5 s a call on the VM.
- **The app's page stopped answering twice** after the machine had been away, each time with its window hidden. The cause is not known, and it has to be found before this ships.
- **The wrapper in the issue is unsafe.** `ssh <alias> mesa "$@"` lets the machine's shell run text from a goal. Only `mesa serve` should cross SSH, with calls on its stdin.
- **Company rules on the Mac do not reach the machine, and today nothing says so.** The owner decided that this is allowed and must be said (see Company rules).

## What it ran on

| | |
| --- | --- |
| Mac | Apple M4 Pro, macOS 27.2.1, tmux 3.7c |
| Machine | container on Docker Desktop: Ubuntu 24.04.5, kernel 7.0.14, arm64, tmux 3.4, systemd as its init, OpenSSH; 12 CPUs and 7.7 GB shared with Docker |
| Network | the machine's SSH port, published on loopback only; a slower network simulated with `tc qdisc add dev eth0 root netem delay 40ms` |
| Agent | a stand-in script named `claude` that echoes what it is sent |

**The VM (part B):** Google Cloud e2-medium, 2 shared CPUs, 3.9 GB of memory, no swap, 30 GB disk, Ubuntu 24.04, kernel 7.0, x86-64. It has no port open to the internet: SSH goes through the cloud's own gateway (IAP), as a `ProxyCommand` in an SSH config. Real agents ran: Claude Code 2.1.357 and Antigravity 1.6.3.

Numbers are from the container unless they say "VM".

```console
$ cargo build --release --locked -p mesa-cli     # in rust:1-bookworm, on main at 8edd4dd79
1 min 38 s, a 33 MB binary that needs only glibc
$ mesa --version && mesa doctor --json
```

The x86-64 binary for the VM was cross-built on the Mac in the same image, with `gcc-x86-64-linux-gnu` as linker: 1 min, 37 MB, and it needs glibc 2.34 or later. One script set the VM up in 50 s: packages, Mesa, the three agents by their own installers, lingering, a profile, a project and the units. The disk then held 4 GB in all.

## Linux run

These ran and did their work: `doctor`, `init`, `register --create`, `projects`, `open` (goal, `--general`, `--terminal`, `--worktree`), `sessions --json`, `send`, `stop`, `attach --print`, `resume --all`, `worktrees list`, `hooks install`, `git status`, `vault init|save|search|context|health`, `daily`, `backup create`, `usage`, `config set`, `automations add|list|status|tick`, `bots create|list`, `profile create|list`, `audit status|export`, `library status`, `diagnostics`.

The issue names `mesa projects add`. There is no such command: it is `mesa register <path> --create`.

On the VM a bot was created and answered a question (`bots create`, `bots ask`), in Structured view. Its Heartbeat was not tried.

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
| Push to the phone only when away: there is no idle time to read, so Mesa takes the person to be at the desk (`phone push` answered `at-desk` on the VM) and never sends. `push-test` does send. | `phone/push.rs` |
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

The two ways, for one call:

```sh
echo '{"id":1,"args":["--json","sessions"],"stdin":null}' | ssh <alias> mesa serve   # one server, a line per call
ssh <alias> mesa --json sessions                                                    # one connection per call
```

On the VM, through the cloud's gateway, with 3 sessions:

| Path | Median | Worst |
| --- | --- | --- |
| On the VM itself, one process per call | 143 ms | 182 ms |
| SSH, `mesa serve` | 206 ms | 1.50 s, the first |
| SSH, one connection per call | 1.46 s | 1.75 s |
| SSH, one process per call over a shared connection | 315 ms | 438 ms |

Most of the 206 ms is the VM's own slower CPU. The app's first 62 calls were all answered after 6 s there, the first after 1.5 s, so its first screen needs a "connecting" state.

**Profile.** The Mac's `MESA_PROFILE` does not cross SSH. The app was on one profile and the machine answered with its `default`. The machine's profile has to be part of the setting and be sent as `mesa --profile <name> serve`.

## Terminal

A session's terminal opened in the app and took typing: `you typed: hello over ssh from the app`. **The app did not change.** `mesa attach --print` gives the machine's own `tmux` arguments, so a small program named `tmux`, first on the `PATH` of the throwaway `HOME`, ran them through `ssh -tt`. The size of the pane followed the window.

| Typing to echo | Median | Worst |
| --- | --- | --- |
| Inside the app | 17 ms | 47 ms |
| A pty outside the app | 9 ms | 16 ms |
| The same with 40 ms delay | 51 ms | 61 ms |
| VM, a pty outside the app | 68 ms | 161 ms |

Outside the app, a script opened `ssh -tt <alias> tmux -L mesa-<profile> attach -t <window>` in a pty, wrote one letter at a time and timed the first byte back (27 letters).

Shipped, this is `ssh -tt` in front of the arguments in `src-tauri/src/terminal.rs`, with each word quoted.

## Live events

The app watches the Mac's own `~/.mesa/<profile>/sessions/events` (`src-tauri/src/events.rs`), so nothing tells it that a session on the machine changed. Time from a change on the machine (a hook event, `mesa hook claude`, run there) to the Board's next look, read from the wrapper's log:

| | Median | Worst |
| --- | --- | --- |
| Today, by the fallback poll, window hidden (5 changes) | 25.9 s | 27.3 s |
| A push over SSH | 0.32 s | 0.36 s |
| The same with 40 ms delay | 0.32 s | 0.36 s |
| VM, by the poll, window hidden (5 looks) | 25.5 s | 28.4 s |
| VM, a push over SSH (10 changes) | 0.43 s | 0.70 s |

A change was one line added to a file in `~/.mesa/<profile>/sessions/events` on the VM, and the end was the next `sessions` call in the log.

With the window in front the poll is every 10 s (from `useSessionEvents.ts`, not measured).

The push was a script on the machine that printed a line per change through a second SSH connection, and touched a file the app watches. **Proposed:** `mesa serve` watches the event folder itself and writes an event line on the stream it already has. That needs no second connection, and works the same on the Mac.

## When the connection drops

The app's own `server.rs` was run outside the window, with one `sessions` call every 3 s. SSH had `ServerAliveInterval 5` and `ServerAliveCountMax 3`. Packets were stopped with `tc qdisc add dev eth0 root netem loss 100%`, and connections refused with `systemctl stop ssh.socket ssh`. On the VM, packets were stopped with `sudo iptables -I INPUT -p tcp --dport 22 -j DROP; sleep 33; sudo iptables -D INPUT -p tcp --dport 22 -j DROP`.

| Case | Calls during it | After it |
| --- | --- | --- |
| Connection killed, network fine (in the app) | all answered, slowest 0.3 s | a new `mesa serve` by itself |
| No packets for 33 s | errors after 0.8 to 16.5 s: "mesa serve exited before it answered" | the first call after it worked; one connection per call from then on |
| No packets for 33 s, with `ConnectTimeout 5` | errors after 1.2 to 17.0 s | the same |
| Refused for 18 s | an error in under 0.1 s | the same |
| VM, no packets for 33 s, `ConnectTimeout 20` | errors after 1.6 to 20.1 s | the same, at 1.4 to 2.6 s a call |
| VM, the person's SSH connections killed | errors after 1.1 to 10.1 s | a new `mesa serve` by itself, 0.2 s a call |

- **It comes back, but slower.** A `mesa serve` that ends before it answers anything sets `broken` in `server.rs`, and from then on every call starts its own SSH until the app restarts: about 0.2 s a call here, and 1.5 s on the VM. The rule is right for a broken binary and wrong for a network.
- **The screen does not say it.** In a headless run of the app's screens (each call its own SSH), the Board kept the old rows as if they were live, and one alert showed SSH's own words, "Connection closed by ... port ...". That alert was still there 13 s after the machine was back.
- **No call ran on the Mac.** What the app falls back to is the same program, so with a wrapper it is SSH again. The log of the wrapper and the server shows every call going to the machine or failing. The shipped version must keep this: a call for a machine has no path to the Mac's `mesa`.
- **A call in flight is not sent again** (from `server.rs`), so after a drop the app cannot tell whether an `open` or a `send` happened. It should look at the sessions again before it offers a retry.
- **A lost connection can leave the old `mesa serve` running on the machine.** The next one then said "no Command socket: another mesa serve answers on it". Setting `ClientAliveInterval` on the machine should end the old one sooner (not tried).
- **Sessions are not touched.** tmux and its sessions went on through every drop.

**The app's page stopped answering twice**, both times with the window hidden:

- In the container, after a 45 s outage. The process was healthy and its main thread idle.
- On the VM, after its restart. The app started a new `mesa serve`, which ended after 5 s, and went on with one connection per call. The page showed "mesa serve exited before it answered", and from about 45 s later it answered none of nine looks in over 2 minutes, until the app was closed for the end of the test.

macOS having suspended a hidden page is a possible cause, but this was not proven, and whether bringing the window to the front helps was not tried. It did not happen when the Mac slept and woke.

**Proposed.** For a machine, no `broken` and no process per call: keep one `mesa serve`, try again after 1, 2, 5, then every 15 s, and at once when the Mac wakes or its network changes. Meanwhile the header says "Not connected to <machine>. Trying again.", the rows are greyed with the time they were last read, and actions are off.

## The Mac asleep

A Claude Code session on the VM ran a script ten times that waits a minute and writes the time. The person then put the Mac to sleep, with the test app open.

| Time (UTC) | What happened | Read from |
| --- | --- | --- |
| 18:21:33 | the session started | the VM |
| 18:22:31 | the Mac slept; it woke by itself for a moment at 18:31:41 and 18:32:15 | the Mac's power log |
| 18:22:31 to 18:31:01 | the ten rounds, about 57 s apart, none missing | the VM |
| 18:31:02 | the session was finished | the VM |
| 18:33:12 | the person woke the Mac | the Mac's power log |
| 18:33:14 | the app started a new `mesa serve` by itself | the wrapper's log |
| 18:33:19 | the row went from "working" to idle with its last words | a log of the app's page, every 2 s |

- While it slept and until 7 s after the wake, the window showed the session as working, with nothing to say that this was old.
- The alert "mesa serve exited before it answered" was in the page from one of the short wakes until at least 18:33:45, half a minute after the row was right, and was gone by 18:34:33. A screenshot by the person, taken later, shows the finished session, its whole terminal and no error.
- The open terminal showed the final text with no new connection for it in the log.
- The 7 s are from the logs. The person did not time it, and whether they clicked is not known.

## A release app

`MESA_CLI` works only in a debug build (ADR-0043). **Proposed** in its place: a setting on the Mac that names a machine by its SSH alias and its profile. The app then runs one fixed command and nothing else:

```text
/usr/bin/ssh -T -o ConnectTimeout=20 -o ServerAliveInterval=5 -o ServerAliveCountMax=3 <alias> mesa --profile <profile> serve
```

- The alias comes from the person's `~/.ssh/config`. Mesa never edits that file, and never holds a key or an address. An alias that starts with `-`, or has anything but letters, digits, `.`, `_` and `-`, is refused.
- Every call is JSON on stdin, so no text from a goal reaches a shell.
- `ConnectTimeout` is 20 because a gateway takes 1 to 2 s to open and a slow one longer. A `ProxyCommand` such as a cloud's command line tool also needs the person's real `HOME` and a `PATH` that finds it, which an app opened from Finder does not have.
- `ssh <alias> mesa serve` does not read the login profile, so `~/.local/bin`, where all three agents install, is not on its `PATH`. The machine's setup must put it there, or Mesa must look there itself.
- It cannot name a program, so it does not reopen what ADR-0043 closed.
- The app and the machine compare versions when they connect, and say so when they differ.
- One window shows one machine or the Mac, chosen where the profile is chosen. A Board that mixes both is not proposed.

About 56 files of the app and 93 of the core say "this Mac". On a machine that is wrong: the Board offered to start "one small background job on this Mac". `CONTEXT.md` used "this machine" for the computer Mesa runs on, and its new entry "Machine" says how to tell the two apart.

Not tried, and needing a decision each: opening a file in the Mac's editor or in Finder, dropping a picture into a chat, the Browser panel on a port of the machine, and sign-ins that come back to a port on the machine while the browser is on the Mac.

## Agents on the machine

Each sign-in was made by the person, on the VM, over `ssh -t <alias>`. No login was copied from the Mac.

| Agent | Install | Sign-in on the machine | In the browser | Where it is kept | Session |
| --- | --- | --- | --- | --- | --- |
| Claude Code 2.1.357 | `curl -fsSL https://claude.ai/install.sh \| bash` | `claude auth login` | open the address it prints, authorize, copy the code and paste it in the terminal | `~/.claude/.credentials.json`, 0600 | goals done, with commits |
| Antigravity 1.6.3 | `curl -fsSL https://antigravity.google/cli/install.sh \| bash` | `agy login --no-browser` | open the address, choose the Google account, copy the code and paste it | a token file in `~/.gemini/antigravity-cli/`, 0600 | a short goal done |
| Codex 0.180.0 | `curl -fsSL https://chatgpt.com/codex/install.sh \| sh` | `codex login --device-auth` prints an address and a one-time code | not tried: the person chose to skip Codex | | not tried |

- After its sign-in each agent is started once in the project by the person, to answer its first questions (theme, trust the folder).
- **Antigravity asks to trust each new worktree**, so a session with `--worktree` stands still until a person answers. Claude Code did not ask again in a worktree of a project it trusts.
- Claude Code stopped to ask before shell commands, as it does on the Mac. For the measurements the invented project allowed them in its own `.claude/settings.json`.
- `make` was not on the VM, and the first session stopped over it. A server image has fewer tools than a Mac with developer tools.

## Listeners

systemd user services, tried for the scheduler. A timer runs `mesa automations tick` every 30 s:

```ini
[Service]
Type=oneshot
Environment=MESA_PROFILE=%i SHELL=/bin/bash LANG=en_US.UTF-8
Environment=PATH=%h/.local/bin:/usr/local/bin:/usr/bin:/bin
WorkingDirectory=%h/.mesa/%i
ExecStart=/usr/local/bin/mesa automations tick
KillMode=process
```

The phone listener is the same with `ExecStart=/usr/local/bin/mesa phone serve`, `Restart=on-failure` and no `Type`. The one at boot is the same with `mesa resume --all --json`. The timer has `OnActiveSec=1` and `OnUnitActiveSec=30`.

- **A tick does nothing until Mesa thinks its scheduler is installed.** `automations install` fails on Linux, so the spike wrote `installed: true`, `observations: {}` and `runs: []` into `~/.mesa/<profile>/automation-state.yaml` by hand. Without it a tick answers `inert: true`.
- **`KillMode=process` is required.** With systemd's default, a tick that opened a session was followed by systemd killing the tmux server and every session in it. With it they live on, but stay in the tick's own group. **Proposed** instead: tmux in a service of its own, that the ticks and SSH both use.
- **Lingering is required, and needs root once:** `sudo loginctl enable-linger <user>`. As the user it said "Access denied".
- **After a reboot with nobody logged in**, the timer ran by itself. tmux and its sessions were gone and their records stayed. **Proposed:** a service that runs `mesa resume --all --interrupted` at boot, once that command knows Linux's boot time.
- **On the VM** the timer opened a Claude Code session for a rule on its minute. After a restart, with nobody logged in, the timer and the phone listener were running and all four sessions had come back, through a service that runs `mesa resume --all` at boot. SSH answered about 73 s after the restart was asked for. `resume --all --interrupted` found none of them.
- **The phone pairs with the machine through the broker, once Mesa can keep a secret there.** This was with the file stand-in for `osascript` (see Secrets), since Mesa as it is fails at the Keychain. The person scanned the code that `mesa phone pair` printed on the VM, beside the pairing the phone already had with the Mac. The list showed, a reply reached the session and was answered in a few seconds, and a test notification arrived. `mesa phone serve` ran as a service with `Restart=on-failure`, 7 to 16 MB, with no restart but the VM's own, and the pairing outlived it. The phone was on Wi-Fi; mobile data was not tried.
- The phone names the machine by the profile only, since Mesa asks macOS for the computer's name. `phone status` says `listening: false` while the service runs: it looks for a LaunchAgent.
- The Slack listener would have the same form and was not tried as a service.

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

On the VM, git over SSH took 1.9 to 2.6 s for five notes, and one pull 285 ms.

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
| Audit log (the app calls it the activity record) | It is written, and sending to a folder works. Sending to a web address fails on the Keychain: `audit status` shows the error, and what waits is kept. | Works with the secret store. The notice says that work on the machine is not in what the company collects. |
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

Two questions for the owner: should adding a machine be written to the Mac's own Audit log, and what should happen when the Mac's Managed config is invalid, which stops new work on the Mac?

## Memory and size

```sh
mesa open <project> --worktree --agent claude --goal "<the seven steps>" --json   # one to three times
free -m; uptime                                                                  # before, during and after
```

On the VM, sampled every 2 s from `/proc/meminfo`, `/proc/stat` and each process's `smaps_rollup`, with `free -m` and `uptime` before and after. "Used" is the whole VM: total less available, 3908 MB in all. Each working session did the same seven steps on the invented project in its own worktree, with tests and six commits, in about a minute.

| | Used, median | Used, peak | Agents (PSS), peak | CPU of 2, median and peak | Load, peak |
| --- | --- | --- | --- | --- | --- |
| Mesa idle, `serve` and the phone listener on | 583 MB | 584 MB | | 1%, 3% | 0.31 |
| One Claude Code session | 714 MB | 727 MB | 251 MB | 4%, 63% | 0.23 |
| Two Claude Code sessions | 779 MB | 806 MB | 351 MB | 7%, 64% | 0.22 |
| Two Claude Code sessions, and Antigravity open | 849 MB | 891 MB | 346 and 284 MB | 9%, 67% | 0.68 |
| One Claude Code session, 960 MB left to the VM | | 53 MB free at the least | 537 MB, with four idle sessions | 9%, 100% | 0.90 |

- No run swapped (there is no swap) or had a process killed.
- **In the third run only two sessions worked.** Antigravity stood at its question about trusting the new worktree. Three sessions working at once were not measured.
- **1 GB:** a program took and locked memory so that 960 MB were left (`mlock`). One session did its whole task, all six commits, in 83 s, while four others stayed open and idle. Memory pressure reached 6%. A real 1 GB VM was not tried.
- **The smallest VM:** by these numbers 2 GB should hold three sessions with room for their builds and tests, but 2 GB itself was not tried. These tasks were small: a compiler or a browser in a session needs its own memory on top.
- An unexplained 2.2 GB for about 4 s was seen once, in a run that was thrown away. No process of the user's had it, and it did not come back.

Mesa's own part, in the container. Read from `/proc/<pid>/smaps_rollup` and `VmRSS` for what stays running, `getrusage` for a tick, and `docker stats` for the container. 8 tmux windows held stand-in agents, so this is Mesa and not the agents.

| | Memory (RSS) |
| --- | --- |
| `mesa serve`, just started | 11 MB |
| `mesa serve`, after 300 looks at the Board | 16 MB |
| tmux server | 5 MB |
| One `automations tick`, while it runs | 18 MB at most, 0.02 s of CPU every 30 s |
| The whole container, with file cache | 107 MB |

## Creating the VM

The first page of the guide, for Google Cloud, with the steps in the order they were done. Other clouds, a VM without an external address, OS Login and the console's own form for a VM were not tried. Steps 1 to 4 are in the web console, 5 in Cloud Shell, the rest in a terminal on the Mac.

**Money, before any machine**

1. Billing: check the account and its country. The currency follows the country and cannot be changed later. With no free trial left, a paid account is needed.
2. Billing, Budgets, Create budget: alerts only, here 10 a month with emails at 50, 90 and 100%. It only warns, and costs can show more than a day late.
3. Make a project only for this, and check that no other project is linked to billing.

**Network, before any machine**

4. Enable the Compute Engine API.
5. A new project's default network lets the whole internet reach SSH and RDP. Close that, and let in only Google's gateway (IAP):

```sh
gcloud services enable iap.googleapis.com --project=<project>
gcloud compute firewall-rules delete default-allow-ssh default-allow-rdp default-allow-icmp --project=<project> --quiet
gcloud compute firewall-rules create allow-ssh-from-iap --project=<project> --network=default \
  --direction=INGRESS --action=ALLOW --rules=tcp:22 --source-ranges=<the IAP range, from Google's docs>
gcloud compute firewall-rules list --project=<project>   # that rule and default-allow-internal, no more
```

**The machine**

6. Sign in on the Mac, in a config folder of its own, so that another `gcloud` sign-in stays as it is. Check the account and the project before going on:

```sh
export CLOUDSDK_CONFIG=$HOME/.config/<folder>
gcloud auth login && gcloud config set project <project>
```

7. Create it. It was running after about 15 s:

```sh
gcloud compute instances create <vm> --project=<project> --zone=<zone> --machine-type=e2-medium \
  --image-family=ubuntu-2404-lts-amd64 --image-project=ubuntu-os-cloud \
  --boot-disk-size=30GB --boot-disk-type=pd-balanced --boot-disk-auto-delete \
  --no-service-account --no-scopes --max-run-duration=12h --instance-termination-action=DELETE
```

- `--no-service-account --no-scopes`: programs on the VM, agents included, get no access to the cloud account.
- The last two flags make a test VM delete itself. **A machine that is to stay leaves them out.** The clock stops while the VM is powered off, and its disk then stays and costs.

**SSH**

8. Make a key only for this VM, and give it a user, which gets `sudo`. The file has one line, `<user>:<public key>`:

```sh
ssh-keygen -t ed25519 -f <key>
gcloud compute instances add-metadata <vm> --project=<project> --zone=<zone> --metadata-from-file=ssh-keys=<file>
```

9. Add the alias to `~/.ssh/config` (the spike used a file of its own, with `ssh -F`):

```text
Host <alias>
  HostName <vm>
  User <user>
  IdentityFile <key>
  IdentitiesOnly yes
  ForwardAgent no
  ServerAliveInterval 5
  ServerAliveCountMax 3
  ProxyCommand env CLOUDSDK_CONFIG=<config folder> gcloud compute start-iap-tunnel <vm> 22 --listen-on-stdin --project=<project> --zone=<zone>
```

10. Check that `ssh <alias>` answers, and that the VM's own address does not answer on port 22.

**Mesa on it**, which the spike's script did in 50 s:

11. `sudo apt-get install tmux git curl ca-certificates python3 rsync make dbus-user-session bubblewrap`
12. Copy the `mesa` binary to `/usr/local/bin`, and run `sudo loginctl enable-linger <user>`.
13. Install the agents, and sign in to each (see Agents on the machine).
14. `mesa init --vault ~/vault`, `mesa register <path> --create`, `mesa hooks install`, and the systemd units (see Listeners).

**With Mesa as it is, this gives sessions, the Board and the terminal, but no phone, no Slack and no scheduler.** Those need the first issue below. The spike used parts made by hand for them (see Secrets and Listeners), which are not for a person to copy.

**Taking it down again**, in this order:

1. Unpair on the phone, then on the VM stop the phone listener and run `mesa phone unpair`.
2. On the VM, sign out of each agent: `claude auth logout`, `agy logout`. Deleting the disk does not end a sign-in.
3. Copy off what is to stay.
4. Delete the VM with its disk: `gcloud compute instances delete <vm> --project=<project> --zone=<zone> --delete-disks=all`
5. List what could still cost, and see that nothing is left: `gcloud compute instances list --project=<project>`, and the same for `disks`, `addresses`, `snapshots` and `images` (`images list --no-standard-images`).

**What it costs**, by Google's price pages on 2026-12-23, before tax: about 0.034 USD an hour for the VM, 0.005 USD an hour for its address and 3.00 USD a month for the disk, so about 31 USD for a full month. Traffic out is about 0.12 USD a GiB after the first.

## Not tried

- Codex's sign-in and session.
- Three sessions working at once; a real VM of 1 or 2 GB; long or heavy work.
- The phone on mobile data; a bot's Heartbeat; the Slack listener as a service; Slack and the other sources with real accounts.
- A company's real library and sign-in on Linux.
- A release build of the app against a machine: it has no way to do it yet.

## Issues to write

1. **Mesa runs on Linux.** Parts: release builds for x86-64 and arm64, and `mesa update` for them; the file secret store; systemd units behind `launch_agent.rs`, with tmux in its own service; the boot time, so that sessions come back after a reboot; `doctor` and the errors in Linux's words.
2. **The app and the CLI use a machine over SSH.** Parts: the machine setting with add, status and remove; one `mesa serve` over SSH with the retry rule and the "not connected" state; why the page stopped answering; the terminal through `ssh -tt`; events on the `serve` stream; the company notice; "this Mac" in the texts, and the actions that only make sense on the Mac.
3. **The vault's copy on the Mac, and the guide.** Parts: git over SSH with a pull on each event; edits from the Mac, with conflicts; the guide's pages (create the VM, sign in the agents, disk and user, lingering).