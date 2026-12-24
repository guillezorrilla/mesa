# ADR-0048: Mesa runs whole on a Linux machine, and the Mac app drives it over SSH

Status: accepted, amends ADR-0030 for a machine. Amended by ADR-0055: a machine is an alias, or an address that Mesa has a key of its own for. Amended by ADR-0058 and ADR-0060: Mesa can make a machine at Google, Amazon and Microsoft.
Date: 2026-12-23

## Context

The owner wants sessions that go on day and night, whatever the Mac does. The app already sends every command to one `mesa serve` over stdio (ADR-0030, ADR-0032), and sessions live in tmux (ADR-0001). So a machine that runs all of Mesa needs only a way for the app to reach it. Two other ways, from orca's documents (`remote-servers.mdx` and `ssh.mdx`, named in #1322), are a server on an open port with a pairing link, and a managed server the app installs. The spike `docs/spikes/mesa-on-a-vm.md` (#1322) tried the first idea in a container and on a real cloud VM.

## Decision

- **The whole of Mesa runs on the machine**: the CLI, the profile, the vault, tmux, the agents and their sign-ins, bots, the scheduler and the phone listener. The Mac app is a client. Nothing is split between the two.
- **SSH is the app's only way in.** The phone goes through the broker, as it does with a Mac. No port is opened and Mesa adds no server of its own. The machine is named by an alias in the person's SSH config, which Mesa never edits. Mesa holds no address and no key.
- **Only `mesa serve` crosses SSH for commands**, with every call as JSON on its stdin. A call is never put on an SSH command line: SSH joins the words and the machine's shell reads them again, so text of a goal ran as a command in the spike. The terminal crosses as `ssh -tt` with each word quoted.
- **A call meant for a machine never runs on the Mac**, also when the machine cannot be reached. It fails and says so. The rule of ADR-0030 that starts the CLI once per call when a server never answered does not hold for a machine: each such call would open its own SSH connection.
- **Agents sign in on the machine**, by the person. No login or token is copied from the Mac.
- **A Mac with a company's Managed config may use a machine** (owner, 2026-12-23). Its rules do not apply there, and that is never silent: the app and the CLI say it when a machine is added and in its status. Rules for Linux are not built in this version.

How secrets are kept on Linux, the systemd units, the retry rule, events over SSH, the setting in a release app and the vault's copy on the Mac are proposed in the spike and decided in the issues that build them.

## How the connection works (#1604, 2026-12-23)

- **One connection per window.** The app keeps one `mesa serve` on the machine it shows, started by `mesa --machine <name> serve`, which becomes the one SSH command core writes. That command asks nothing and forwards nothing. An alias is letters, digits, `.`, `_` and `-`, and never starts with `-`.
- **The retry rule.** A lost connection is tried again after 1, 2 and 5 s, then every 15 s, and at once when the Mac wakes, its network changes or the person presses Connect.
- **What is sent again.** A call the machine handed back unrun goes again on the new connection. One that was sent and lost may have run: it fails with `machine_lost` and is not repeated, and the app keeps actions off after a reconnect until it has read the sessions again. While the machine is away a call fails with `machine_away`.
- **`mesa serve` carries more**, as a machine's caller has only that stream: `{"id","args","ask":true}` asks for a call's stdin when the command reads it, `{"id","args","follow":true}` streams a chat, and `{"id","events":true}` writes `{"event":"sessions"}` when a hook wrote an event, a session came or went, or its name, goal, progress or status was set. With `"quiet":1800` in a request the app and the CLI say that they write an empty line every 15 s, and a server that gets no byte for 30 minutes ends with what it follows, once the calls it runs have answered: a short sleep of the Mac or a large file on a slow line does not end it. It is needed as the machine's SSH can keep a connection for hours after the Mac or the network is gone.
- **Notifications** come from the machine the window shows, and from this Mac always. A machine that is not shown has no connection, so its notices wait in its Inbox, and go to its phone.
- **The hidden page.** WebKit suspends a page about 4 minutes after its window is hidden, on a Mac with no machine too: its timers stop, and it answers again when the window shows. The app now asks for `backgroundThrottling: "throttle"`, which slows a hidden page instead. macOS 14 and newer have it; on an older one the page still sleeps. `swift apps/desktop/scripts/hidden-page.swift` shows both.

## Consequences

- Work goes on with the Mac asleep: a 10 minute session finished on the VM, and the row in the app was right 7 s after the wake.
- Everything on the Keychain or launchd needs a second implementation for Linux, and Mesa needs Linux builds.
- A person who can sign in to the machine as its user has everything on it: the vault, the agents' sign-ins and Mesa's secrets.
- What the app shows can be old when the network is away, so it has to say when it is not connected.
- Company rules, the Company sign-in and the company's copy of the Audit log do not cover work on a machine.
- Twice in the spike the app's page stopped answering, with its window hidden, after the machine had been away. The machine had no part in it: see "The hidden page" below.
- The app must stop saying "this Mac" about a machine, and features that open something on the Mac (an editor, Finder, a browser on a local port) need their own answer.

## Evidence

`docs/spikes/mesa-on-a-vm.md`. On the VM a `sessions` call took 206 ms over a kept connection and 1.46 s with a connection per call, and typing came back in 68 ms (medians). Two sessions working and a third agent open took 891 MB, the whole VM included. With a stand-in that keeps secrets in files and systemd units written by hand, neither of which Mesa has yet, the phone paired with the VM through the broker, and after a restart its sessions, the scheduler and the phone listener came back with nobody signed in.
