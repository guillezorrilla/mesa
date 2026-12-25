# ADR-0051: This Mac is copied to a machine by the move engine, and goes over only when the person says so

Status: accepted, amended 2026-12-24, extends ADR-0047 (the engine) and ADR-0048 (what crosses SSH)
Date: 2026-12-23

## Context

A machine (ADR-0048) starts empty. A person who wants to go on there has projects, sessions with their chats, bots, Automations, settings, prompts, skills and a vault on the Mac. ADR-0047 moves projects between two profiles of one Mac: it plans in units, keeps a journal, copies, checks, and takes back. #1607 does the same with a target on another computer.

## Decision

- **One engine, one journal.** `mesa machines move <name>` plans with the units, steps and journal of `mesa profile move`. The journal stays on the Mac. What is new is where a thing can be: a path under the home folder, for a project's folder, a worktree and a chat.
- **The Mac asks and the machine answers**, through `mesa machines arrive` over the kept-open `mesa serve` of ADR-0048: one JSON request on stdin, files in it as base64, a large file in parts. No name of a file or project is ever in a command. Both sides must be the same version of Mesa, as ADR-0048 has it. The vault goes by the git copy of ADR-0050; into one that is there and that nobody used, or that an undo left in part, the notes it lacks go one by one.
- **Nothing on the Mac changes and nothing on the machine is written over.** A project with a name or folder that is taken there is named and left out, with what needs it; so is the second of two projects that would get one folder there. Every file is read again there and its hash compared.
- **A cut-off copy goes on with the same command.** The journal says what each thing becomes before it is sent, so what arrived is known and is not sent twice. Of a large file that was cut off, the parts that arrived stay and are used.
- **A later copy takes nothing back that was done there.** What was removed there stays removed. A project nobody used there is brought up to date. One that was gone on with gets only the commits it lacks and the branch of a worktree that goes along, for a session that ended since; the rest of it stays as it is there, and the check says so. A branch that a worktree there is on does not move unless that worktree goes along, and a merge or rebase that ended here and is still open there is named.
- **Undo works in whole units**, those that need others first. A project in which a file was changed or added there stays whole, and so does what a session that stays needs. Notes go one by one. What going over to the machine switched on there is the move's own doing, so an undo removes it too, and turns off what stays there because a person changed it; else a bot could run in both once it is resumed on the Mac. Going over a second time starts only what is on here by then, or what the first time did not get to: what a person stopped there stays off. An undo that was cut off is ended before anything goes there again.
- **Another machine under the same name starts nothing by itself.** The move leaves a mark in the profile it went to. Without it the machine is another one, and Mesa cannot see whether the first still runs: going over is refused until it is copied again, and then only what is on here starts there. The check and an undo name what was on on the first, so the person turns that off.
- **Paths are changed for the machine**: a path under the Mac's home folder or profile is the same path under the machine's. A setting that names a path only a Mac has stays and is named.
- **No key crosses by itself.** A file that looks like it holds keys, by its name or by what is in it, stays unless the person ticks it. This also holds when git ignores it, when git has it but not as it is now, and for a file with such a name up to three folders deep in one that git ignores. A sign-in in a git remote's address is taken out, and the git settings that name a program or a credential stay, as do a hook with a key in it and any file in the git folder that git did not make. Keys, sign-ins, phone pairings, Slack and sharing stay. A key found in a chat, a prompt, a bot or an Automation is named by its kind, and that goes: the person decides with `--without`. In a project's file over 16 MB Mesa does not look, and the check says so.
- **What git ignores stays**, such as `node_modules` and build output, and so does a link that leads out of the folder.
- **Chats go where the agent looks for them**: Claude Code's under the name of the new folder, Codex's and Antigravity's under their id. For Antigravity the folder's address is changed in the copy of the chat, in a record that is not documented. A record that Mesa does not know is copied as it is, and the check says that commands will not work in that session. Going on with a copied Codex session was not tried, and the check says so.
- **Going over is its own step.** Bots arrive paused and Automations off. `mesa machines moves use <name>` first turns off here those that came with the move, reads that they are off, and only then starts them there. When the connection drops between the two, they are on in neither, and the same command goes on. They are never on in both. A bot whose workers still run here, or whose turn could not be stopped, is paused here and not started there: the person goes over again once those ended.
- **Only a person moves.** The commands refuse inside a session. The Audit log has `machine.moved_to` and `machine.move_undone`, with the machine's name in Mesa; the first is written when a copy begins, so one that is never finished is there too. The records that arrive are held back from the machine's log, as in ADR-0047, and the notice of ADR-0048 on a company's rules is shown before the copy.

## Considered

- **`rsync` or `scp`**: neither knows which file came with the move and which the person changed since, so an undo and a clash could not be told. They also need a second way in beside `mesa serve`.
- **A git clone from the remote**: leaves out changes that are not committed, branches that were not pushed, and projects without a remote.
- **Moving the originals**: an error would then cost the person their work. Removing them is left to the person.

## Consequences

- The Mac reads and hashes every file that goes on each run, also for `--dry-run`. A large project takes minutes.
- Going back from the machine to the Mac, and between machines, is not there. After going over, both sides change on their own.
- A running session stays. The person runs the same move again when it ended.
- A file over 16 MB is not read for keys, and one deeper in an ignored folder is not offered.
- The tools a project needs are installed by the person.
- A new version of Antigravity can change its record. Sessions of it then go on without commands until `moves/machine/chats/antigravity.rs` knows the new one.

## Evidence

The resumed chats: docs/spikes/move-sessions-to-a-machine.md. The two homes before and after a move, a copy cut at each request and at each answer, and a clash: `rust/mesa-cli/tests/app_machine_move.rs`. Going over: `app_machine_use.rs`. An undo: `app_machine_move_undo.rs`. A machine that was used between two copies: `app_machine_move_again.rs`. Where keys hide: `app_machine_move_keys.rs`.

## Amended 2026-12-24: the journal says each step (#1687)

The app guessed the steps of a copy from the bytes that had gone, so a short step never showed and the comparison looked like nothing. Each row of `mesa machines moves --json` has `steps` now, in the order in which they run, the comparison included: `done`, `now`, `stopped` or `todo`. The page draws those, and before the first of them is known the steps of what was chosen; it shows one that ended between two looks for a moment, and at the end waits for the person.
