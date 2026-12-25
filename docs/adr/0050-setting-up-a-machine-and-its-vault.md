# ADR-0050: A machine is set up from the Mac, and its vault is copied back by git over the same SSH alias

Status: accepted, amended 2026-12-24, amends ADR-0048 (what crosses SSH), amended by ADR-0057 (code hosts are signed in to the same way). Amended by ADR-0055: the app installs after a yes, in a terminal in its window, and the services are set up without a question.
Date: 2026-12-23

## Context

ADR-0048 has the whole of Mesa on a Linux machine, the vault and the agents' sign-ins included. A person then has to install Mesa there, keep its programs running, sign in to each agent and lay out a vault, all in a terminal, and cannot read the machine's notes on the Mac. #1605 does these from the app.

## Decision

- **A step is done when the machine shows it.** `mesa machines setup <name>` reads the machine each time and keeps only which steps the person skipped. It installs nothing. What needs `sudo` is a command to copy: Mesa never runs `sudo`.
- **An agent signs in by its own program, from inside Mesa.** `mesa agents sign-in <agent>` on the machine runs the agent's own sign-in in a hidden terminal, and `mesa machines sign-in` on the Mac opens the page it prints. Only that agent's own page is opened, by its host and path, and for Google by the program that asks, once a sign-in. The Mac checks it again, whatever the machine says. The code the person pastes crosses on stdin, never in an argument, a log, an error or a record. No sign-in leaves the machine.
- **The vault lives on the machine**, new or copied once from the Mac after a yes. The copy never changes the Mac's vault.
- **The Mac keeps a copy for reading**, in `~/Mesa vaults/<name> (copy for reading)`. Its history is a git repository beside the vault, `~/.mesa/<profile>/vault-history.git`, not in it. While a caller waits for news, `mesa serve` commits what changed every 3 s and says `{"event":"vault"}`; the app then fetches.
- **Git is the second thing that crosses SSH.** ADR-0048 said only `mesa serve` does. Git runs over the same alias and options, with no shell text of the person's, and with the person's git settings, hooks and filters left out. There is no remote at another service.
- **The machine is not trusted with the Mac.** The copy takes notes and attachments alone (the kinds Obsidian opens, and plain text), under names without a leading dot, and never as files that can be run. So no plugin, git repository, shell or editor setting arrives with the notes. Links are left out, and so are the files that instruct an agent (`AGENTS.md` and the like), as one started in the copy would obey the machine.
- **One way, and nothing is written over.** A file changed in the copy stops the sync, which names it and leaves both versions. Edits do not go back to the machine.

## Why git

It moves only what changed, checks what it received, and tells an edit from an old copy without a protocol of ours. `rsync` cannot tell an edit from an old file, and sending notes through `mesa serve` would need all of that written again.

## Consequences

- The vault's past versions stay on the machine and on the Mac: deleting a note does not remove it from the history.
- The copy moves on only while the window shows the machine. The app says when it was last in step.
- When an agent changes what its sign-in prints, or the address of its page, the sign-in fails with the command to run in a terminal, until `agents/sign_in/ways.rs` is updated.
- A git repository inside a vault is kept as its commit alone, and a file of another kind stays on the machine.
- Git and a reply of the machine have no limit of size, so a machine that was broken into could fill the Mac's disk or memory.

## Evidence

On 2026-12-23, in a local container (Ubuntu 24.04, systemd, OpenSSH) with a throwaway profile and an invented agent, the app's screens went from no Mesa to a session. A note saved there was on the Mac after 2.6, 3.0 and 3.1 s. An edit in the copy stopped it, with both versions kept. What the real agents print (Claude Code 2.1.357, Antigravity 1.6.3, Codex 0.180.0) was read in a container up to the address; no real account was signed in.

## Amended 2026-12-24: the first session is not held by an agent's own first pages (#1687)

An agent that was signed in and never opened asks things before it works: its colours, its maker's notes and terms, and whether it trusts a folder. On a machine nobody sees those pages, and the session looked idle.

- **What is only a taste Mesa sets**, and never over what is there: Claude Code's theme follows the terminal.
- **Trust is the person's, asked once.** The setup has a step more, "Your projects' folders", shown once an agent is signed in: `mesa machines setup <name> --trust projects|ask`, on the machine `mesa agents trust`. The question carries what Claude Code's own notes say, that agents make mistakes and run code, so its answer ends those notes too. Only after `projects` does Mesa write a folder into an agent's own list, for that project and the worktree as a session starts, and an entry that is there stays as it is. After `ask` each agent asks for itself. No trust comes from the Mac, and a session cannot answer.
- **Terms are read and answered on the agent's own page.** Antigravity has them after its sign-in. Mesa opens it in a terminal in the window (`mesa machines welcome`), and types nothing.
- **A session on such a page needs the person.** Its screen is read as `waiting-question`, not idle.
- **The default agent is one that is signed in.** After a sign-in on a machine, and once its profile is made or copied, when the profile's default agent is not signed in there and another is, that one becomes the default. The profile on the Mac is not changed.

Read off Claude Code 2.1.358, Codex 0.180.0 and Antigravity 1.6.4 in a container, with invented keys. Antigravity's pages after its sign-in were not reached, and are known by their titles alone. Between two local containers over real SSH, a real Claude Code with an invented key opened in a project and in a new worktree straight at its goal, and one with nothing answered was read as waiting for the person. When an agent changes its pages, they show in the session, which says that it needs the person.
