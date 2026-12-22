# ADR-0047: Projects move to another profile as a checked copy, and their past stays out of its Audit log

Status: accepted
Date: 2026-12-22

## Context

A person who used one profile for everything needs some of its projects in another one, most often because a company now manages a profile (ADR-0043) and collects its Audit log (ADR-0044). What belongs to a project is in many places: the registry, the vault, Receipts, Session records, usage, prompts, Automations, bots. Two things can go wrong for good. Something of another project ends up in a profile a company reads. Or the past of a project is sent to the company because the whole history of a listed profile is.

## Decision

- `mesa profile move <projects> --to <profile>` copies, reads the copy again and leaves the original. `mesa profile moves finish <id>` removes the original and `mesa profile moves undo <id>` the copy, each on a yes of its own. Only a person runs them, never a session.
- A journal in the old profile, `moves/<id>.json`, is written before anything is placed: for each thing its place, the hash of the original and the hash of what arrives. The same command goes on with a move that was cut off. An end removes only what still has the hash the journal has, by whole units, and names what it left.
- Every thing is sorted into goes, asks or stays by one rule: it goes only when it is of a chosen project and its text names no other project of the old profile. Names are whole words, case aside, and also count inside escaped text. Too many questions are the price of no leak. The person takes one along with `--take`.
- Each profile has a vault of its own (owner, 2026-12-22). When the target has none, or another profile uses its vault, by the real folders and not only by the path, the move says so and copies nothing until a new one is made with `--vault`. A vault another profile uses is refused.
- `--whole-vault` copies everything in the vault, personal notes too, for a person who wants that. It is always a copy: the old vault stays as it is, also after `finish`. It is never the default, and before it the person reads whether a company collects the target. Hidden folders stay, as a plugin's settings there can hold a key, and so do `AGENTS.md` and `log.md`, of which each vault has its own.
- Nothing in the target is written over. A unit of which any part is there already, and is another thing, is a clash and is left out whole.
- Records that arrive are on a mark in the target, `audit/moved.json`, written before the first of them is placed, whether or not a company collects the profile yet. The log leaves out what the mark holds: it takes no number, so the numbers and the hash chain have no gap and tell no lie. The log does say that projects came and how many records are held (`project.moved_in`).
- `mesa audit include` empties the mark after saying how many records there are and where they go, and the log notes it (`records.included`). They are then added at the end with new numbers. A mark that does not read holds everything back and says so. Taking the past out of what the company gets without telling it that something is held was left out on purpose.
- What a company is still owed goes first: `finish` refuses while records of the old profile wait to be sent.
- Bots arrive paused and Automations off, so that nothing works twice while both copies are there. Approved scripts are asked for again.
- No key, sign-in or phone pairing is copied: the person gets a list of what to connect.

## Consequences

- What stays in the old profile, always: running sessions, worktrees and the projects' folders, the decision log, reports, notifications, the run history of Automations, a bot's advice and proposals, shares, library drafts, Skills, daily notes and the vault's `log.md`, and settings in `config.yaml` that name a project. They are either of the whole profile, bound to this Mac's state, or not tied to one project.
- A log can be told apart from one that never held anything, by its events. A person can still hold work back by other means (docs/audit-log.md, "What the log cannot prove").
- After `finish` a move is undone by moving the projects back.
- A short link in a note that was already in the target can become ambiguous through a note that arrives.
- A target that shared the vault gets a new one; what it wrote in the old one stays there, unless the whole vault goes along.

## Evidence

`rust/mesa-cli/tests/app_profile_move.rs`, `app_profile_move_managed.rs`, `app_profile_move_edges.rs` and `app_profile_move_vault.rs` move two of four invented projects between two fixture profiles, compare vaults, registries and records before and after, and look for the words of the others in every file of the target.
