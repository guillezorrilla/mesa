# ADR-0055: Mesa connects a machine itself, with a key and files of its own

Status: accepted, amends ADR-0048 (how a machine is named, and what Mesa holds) and ADR-0050 (installing, and what the setup asks). Amended by ADR-0058 for a machine Mesa makes at Google: its gateway, its key and the yes to the install. Amended by ADR-0060 for one at Amazon or Microsoft: the options that lead to its address.
Date: 2026-12-24

## Context

ADR-0048 took a machine by its alias in the person's SSH config, and held neither an address nor a key. So a person first made a key, wrote lines in a file, signed in once in a terminal, pasted the install commands there and went through a setup in four parts, all before their first session. #1659 asks for one field, `user@address`, and for one press that brings their work.

## Decision

- **Two ways to a machine.** An alias of the person's SSH config, as before, whose key and address stay theirs. Or `user@address`, with a port if it is not 22: that one is Mesa's own, and Mesa holds its address and a key. A machine behind a gateway is an alias.
- **What Mesa keeps is in its own files**, in `~/.mesa/.machine-keys/<address>/`, which only the user can read: a key made for this one machine, and the machine's own key. The passphrase of the first is random and is in the Keychain. `~/.ssh` is read and never written. For a machine of Mesa's own, `ssh` runs with `-F /dev/null` and every option on its command line, so nothing in the person's config, such as a forwarded agent, applies to it. Mesa writes no SSH config of its own: a file that includes the person's would have been a second place that says how a machine is reached.
- **One module writes each `ssh` command line**, `machines/ssh.rs`: for commands, the terminal, git, and the first connection. A gateway that Mesa itself sets up later has its one option there.
- **A machine not known yet waits for a yes** to its fingerprint. The connection that carries the password takes that exact key and no other, so when it changes in between, nothing is sent. A key that is not the one the person's own `ssh` knew is refused before a password is asked.
- **The password is asked once** and crosses on stdin. `ssh` gets it, and the key's passphrase, from `mesa` as its askpass program, which answers only the exact question of OpenSSH that it was started for and never one that the machine wrote. After the first connection password and keyboard-interactive sign-in are off, so nothing waits for a person.
- **The line in the machine's `authorized_keys` is `restrict,pty`**: no forwarding of ports or of an agent. A try that was cut off is gone on with by the next one, with the same key, and the line is never there twice. Removing the machine takes the line out there, and says so when it could not; the key, its passphrase and the machine's key go from the Mac in either case.
- **Mesa runs the install after a yes.** The command is fixed, is shown first, and runs in a terminal inside the window. The person types a `sudo` password there, which Mesa neither reads nor keeps. The app names the machine and never a command.
- **Connecting says where it stands**: `mesa machines connect` goes on until it needs something only the person has, or something fails, and says which step that is. The same command goes on from there.
- **The services are not asked about.** They are set up with the vault, at the end of a copy, and by a connect that finds them missing.
- **One press brings the work.** The move of ADR-0051 is as careful as it was: it reads every file, asks about one that may hold keys, and compares each copy. Only its pages are fewer, and what stays can be read before the copy.

## Considered

- **An SSH config under `~/.mesa/` that includes the person's**: `-F` leaves out `/etc/ssh/ssh_config`, the person's options would apply to a machine that is Mesa's, and it would be written again on each change.
- **The person's own key**: it opens their other computers too, and Mesa would need its passphrase.
- **Keeping the password**: it opens `sudo` as well as SSH.
- **Running the install without a terminal**: `sudo` asks for a password there, which Mesa would then have to read.

## Consequences

- A copy of the profile folder has the key but not its passphrase, so on another Mac the machine is connected again.
- Someone who can use this Mac as its user can use the machine, as with a key in `~/.ssh`.
- When OpenSSH changes the words of its two questions, the askpass answers neither, and the connect says that it was not let in.
- A machine that takes neither a password nor a key of this Mac is an alias, or gets its key at a cloud (#1660).

## Evidence

`rust/mesa-cli/tests/app_machine_connect.rs`, with a stand-in for `ssh`: a name that works, a first connection, a wrong password, a key that changes before the password, a question written by the machine, a cut-off install that goes on, a removal, and the two files in `~/.ssh` byte for byte the same.

On 2026-12-24, over real OpenSSH between two local containers (OpenSSH 9.2 to Ubuntu 24.04 with systemd) with invented content: from `user@address` with a password to the install, a copied project with its uncommitted change, and a session of a stand-in agent. A wrong fingerprint sent no password, a wrong password could be tried again, a machine with new host keys was refused, and the password was in no file of the home. Removing took the line out of `authorized_keys`.
