# Spike: an ended session copied to a machine and resumed there

Date: 2026-12-23. Issue: #1607, epic #1321. Question: `mesa machines move` copies an ended session from the Mac to a Linux machine, where its folder has another path. Does each agent then find the chat, and go on with it in the new folder?

## Outcome

| Agent | A project folder | A worktree | What the copy needs |
| --- | --- | --- | --- |
| Claude Code 2.1.357 | goes on | goes on | the chat's file, in the folder named after the new path |
| Antigravity 1.6.3 | goes on | goes on | the chat's files, and the folder's address changed in the chat's own record |
| Codex 0.180.0 | **not tried** | **not tried** | not known |

"Goes on" means: the agent was given the copied chat in the new folder, knew a word that only the first chat had, and read a file at its new path, with a change made after the first chat.

Without the changed record, **Antigravity goes on only in part**: it knows the chat and reads files, but every command it runs fails, as it starts in the Mac's folder:

```text
Command failed to run: /Users/otter/.mesa/default/worktrees/tide-pool/session-kelp: no such directory.
```

`--add-dir <new folder>` did not help.

## How it was tried

A local container (Ubuntu 24.04, arm64) with one user, each agent from its own installer, and an invented project of two files with one worktree. The owner signed in to Claude Code and Antigravity in it. No sign-in of the Mac was used, read or copied. The owner left Codex out.

1. The first chats were made under `/Users/otter/src/tide-pool` and `/Users/otter/.mesa/default/worktrees/tide-pool/session-kelp`: a secret word, and a file to read with the agent's tool. Then they ended.
2. A line was added to that file, not committed. The project and the worktree were copied under `/home/otter`, with the two paths that tie a worktree to its repository changed (`.git` in the worktree, `.git/worktrees/<name>/gitdir` in the project).
3. `/Users/otter` and the agents' own files of the chats were moved out of reach. Only what the table names was put back.
4. Each chat was resumed in its new folder, asked for the word, and told to read the file again and to run `git`.

Claude Code was resumed in its terminal screen (`claude --resume <id>`), as Mesa does. Antigravity was resumed with `agy -p ... --conversation <id>`: its screen first asks a new user to accept terms, which is not for a test to answer.

## Where each agent keeps a chat

**Claude Code**: `~/.claude/projects/<folder>/<id>.jsonl`, `<folder>` being the path with every character but letters and digits as `-`. Each line has the `cwd` of its time.

- The lines need no change. The copy kept its old ones with the Mac's path, and wrote new ones with the new path to the same file.
- It also found a chat left in the folder of the old path, by its id. Mesa's own readers look in the folder of the new path, so the copy goes there.
- The chat saw both paths and said so: "My first read used the /Users/otter/... path, but the working directory is now under /home/otter/...".

**Antigravity**: `~/.gemini/antigravity-cli/conversations/<id>.db` (SQLite), and `brain/<id>/` with its transcript. Neither is named by the folder.

- A copied chat is listed (`agy conversations list`) with no entry in `conversation_summaries.db`, which it makes again by itself.
- Commands start in the folder that `trajectory_metadata_blob` in the chat's database names, as a `file://` address, three times, in a protobuf message. With those three changed, and nothing else, `pwd` and `git` ran in the new folder.
- This format is not documented. A version that changes it is one where the record cannot be changed: the chat then goes on without commands, and Mesa has to say so.

**Codex**: `~/.codex/sessions/<date>/rollout-<time>-<id>.jsonl`, with the folder in its first line. With an invented chat and no account, Codex put the copied file in its own index by itself, under the old path. Mesa resumes with `-C <folder>` (docs/spikes/codex.md). Whether it then goes on is not known.

## What the first start asks

On a machine where an agent was signed in with its command and never opened, its screen asks some things once, before the chat shows: Claude Code for a colour theme and a security note, Antigravity for colours and its terms. Claude Code then asks for each new folder if it is trusted, the worktree included. A person answers these in the first session. No trust is copied. Since #1687 they are answered during the sign-in (ADR-0050, amended 2026-12-24).

## Not tried

- Codex, with an account.
- Antigravity's own screen, and Mesa's Structured view (ACP), with a copied chat.
- A chat made on a real Mac: the first chats were made on Linux under a Mac's path. The files have the same form on both, as far as the layout on a Mac shows.
- Subagents, attached pictures, and a chat of another agent version than the machine's.
