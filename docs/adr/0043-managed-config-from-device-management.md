# ADR-0043: A managed config from device management stands above the profile

Status: accepted
Date: 2026-12-21

## Context

A company must decide which agents run, with which flags, and what leaves each Mac, with no Mesa server (epic #1378). A setting the person can edit does not decide that. The evidence, the key tables and what leaves the Mac today are in [docs/spikes/managed-config.md](../spikes/managed-config.md).

## Decision

- The managed config is one property list for the machine, at `/Library/Managed Preferences/com.guillezorrilla.mesa.plist`. Mesa reads the file itself, and trusts it only as a regular file that root owns and only root can write, in such a folder. The per-user folder is not read, and `mesa doctor` says so when the file is only there.
- It stands above the project, the profile and the command line, in every profile. It may hold the keys `profile/managed/keys.rs` lists; `vault`, `keys` and commands never.
- One owner reads it, `profile/managed/`, again at each question, so a process that lives long is never behind it. Whoever sends something or starts an agent asks that owner itself; the gate before a command runs is not the only stop.
- It fails closed, on an unknown key too. Nothing new starts, no setting changes and Mesa sends nothing; running sessions go on, and can be seen, attached to and stopped.
- An act a rule forbids is `managed_blocked` and names the key. It is never left out without a word.
- No variable, flag or setting names another path in a release build. While a managed config exists, endpoints from the environment and `~/.curlrc` are ignored.
- What a switch turns off is asked at the one place that sends it, so the CLI, the app, a hook, the scheduler and a listener meet the same answer. A listener that launchd keeps ends without a failure, or launchd would start it again.
- `mesa doctor --json` lists under `egress` each place Mesa sends to, with its address or `off`, and whether the company decides it.
- Shares made before a rule stay and can always be removed. The Keychain keeps the access key of a bucket used before until its last share is gone, and each key names the bucket it is for, so a company's bucket never gets the person's key.
- The Company library of the file is joined only by the profiles the file names, by itself, and their person cannot leave it. No profile joins another or starts one.
- The audit sink gets only the records of the profiles the file names. Nothing is sent when none matches.
- The file is readable by every program of the person's. Of what it holds, the company key for shares and a sign-in client's secret are never printed.

## Consequences

- No file costs nothing measurable; a file costs about 0.04 ms at each question.
- An administrator updates Mesa before using a key that is new.
- It does not stop a person with admin rights, an older or changed Mesa, or an agent run outside Mesa. The agents' own managed settings are needed beside it.
- Work done in a personal profile follows the rules and is not in the company's log.
- `plist` becomes a dependency of mesa-core.
