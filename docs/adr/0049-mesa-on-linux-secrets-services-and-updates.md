# ADR-0049: On Linux, secrets are files, services are the person's systemd units, and mesa updates itself

Status: accepted, amends ADR-0014 (where tokens live), ADR-0017 (what a release holds) and ADR-0018 (one installer) for Linux
Date: 2026-12-23

## Context

ADR-0048 has the whole of Mesa run on a Linux machine. Three parts of it were macOS alone: the Keychain, launchd, and the update that the app installs. The spike (`docs/spikes/mesa-on-a-vm.md`) proposed an answer for the first two and tried stand-ins for them. This is what was built (#1603).

One rule holds for all: a module has one interface and an implementation a system, and its callers do not learn which. `shared/system.rs` is the one place that says which system this is.

## Decision

**Secrets.** Each is one file in `~/.mesa/secrets/`, named `<service>@<account>`; the folder is 0700 and the files 0600 (`shared/keychain/files.rs`). A write goes to a temporary file that is renamed into place, under a lock. The folder and the files are opened without following a link and checked as opened. One that others can read or write, that is a link, or that belongs to another user is refused, and the message names the path and the command that repairs it: Mesa does not repair it by itself, as somebody may have read it. They are not encrypted. Whoever can sign in as the user, and root, can read them. The Secret Service needs a session that someone unlocked, and a server that restarts alone has none.

**Services.** They are units of the person's own systemd (`shared/launch_agent/systemd.rs`), `com.mesa.<name>.<profile>`: the scheduler a timer, each listener a service that is started again when it fails. While a profile has any of them it also has `com.mesa.resume.<profile>`, which runs `mesa resume --all --interrupted` when the machine starts. They use `KillMode=process`, as what a tick started is not the tick's to end.

**tmux** is started in a scope of its own (`systemd-run --user --scope`), so it ends neither with the unit nor with the SSH connection that opened the first session. That needs lingering. Without it the person's systemd ends at sign-out with every scope in it, so tmux is then started as on a Mac.

**Lingering** needs an administrator once. Mesa never runs `sudo`: the commands that install a service, and `mesa doctor`, print the one line.

**A release** also holds `mesa` for x86-64 and arm64, built on Ubuntu 22.04 and so for glibc 2.35 or newer, with build provenance and a signature by the updater's key. The signature names the version it was made for.

**`mesa update install` on Linux** downloads and replaces the binary itself, as there is no app to hand it to. ADR-0018's reasons for one installer hold: there is still one a system, and one public key, which it reads from the app's `tauri.conf.json`. The file is refused unless the key signed it, as the version it is offered as; a signature of minisign's older kind is refused too. Then it is unpacked beside the binary, has to say its version, and takes the binary's place by one rename. What runs goes on with the binary it has; the listeners are started again. Checking the signature takes one new dependency, `minisign-verify` 0.2.5, pinned, with none of its own: the version the app's updater has.

**The first install** is `install.sh`, published with each release. It has the SHA-256 of that release's two files in it and puts nothing in place that has another.

**Company rules** are not read on Linux (ADR-0048), and `mesa doctor` and `mesa config` say so. What only a Mac can do (Obsidian, a browser, Finder, a key behind Touch ID) says that it needs the Mac.

## Consequences

- A backup of the home folder holds the secrets in the clear, unless it leaves `~/.mesa/secrets` out.
- `install.sh` is as trustworthy as GitHub's release page: its checksums find a damaged or swapped file, not a release page somebody took over. Who wants more checks the file's provenance with `gh attestation verify`. From then on `mesa update` trusts the key alone.
- Losing the updater's key ends updates on Linux too (ADR-0017).
- A release by hand first needs the Linux files from the workflow (docs/release.md).
- Another service manager, musl (Alpine) and distribution packages are not supported.

## Evidence

On 2026-12-23, a release build made by `linux.sh` in Ubuntu 22.04 on arm64 (33.9 MB, 12.5 MB packed, newest glibc symbol 2.34) ran in a container with systemd as its init, a throwaway profile, an invented agent and a broker of the test's own:

- `install.sh` put it in place, its download being served by a stand-in for `curl`. `mesa doctor` named the missing agents, lingering and the hooks in Linux's words.
- With lingering on, `automations install` and `phone pair` left running units, and `phone status` said `listening: true`. `stat` printed 700 for the secrets folder and 600 for its file.
- A tick opened two sessions. tmux was in a scope of its own, outside the scheduler's unit, and both sessions lived on when the units were stopped and restarted.
- After a restart of the container with nobody signed in, both sessions were open again, and the scheduler and the phone listener ran.
- The first try found what no fake had: Ubuntu's container has no `/etc/localtime`, and the scheduler refused to run a rule. Such a machine is now read as UTC, as every other program on it does.

The update is tested on files signed by Tauri's own signer with a throwaway key: a wrong key, a changed file, no signature, a signature of the older kind, and an older release offered as a newer one all leave the binary as it was. Not tried: a real release's download from GitHub, as none has Linux files yet, and a machine with another architecture's file.
