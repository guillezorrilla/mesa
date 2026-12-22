# ADR-0042: A company library is a signed git repository that a profile reads and never writes

Status: accepted
Date: 2026-12-21

## Context

A company wants its people to share Skills, bots and notes and to improve them for each other, with no Mesa server (#1378). An approved Skill is instructions that reach every Mac with nobody looking again, so the approval must hold without trusting the app that shows it. The design, the attacks tried and the proof on a real GitHub repository are in [docs/spikes/org-repo.md](../spikes/org-repo.md).

## Decision

### The repository

- The library is a private git repository the company owns. Rules are not in it: they are in the managed config and hold in every profile.
- A Mac is given the address and the first version's commit id, by the managed config or an invitation. Everything after is checked from there.
- A profile reads its versions from read-only folders and never writes into one. A profile still owns one vault, the only one Mesa writes to. Work and personal stay two profiles.
- Nobody's use is counted for the company.

### Two locks, and a check that cannot decide refuses

- **The host** lets nothing into the main branch that a second person did not approve, administrators included, and a library is not started where it cannot.
- **Each Mac** uses a version only when its first version is the one it was given; its mark is signed with the approval key of someone the last good version names; the signature is for its number; it follows the last good version in a straight line; its approver wrote none of it; it is in the main branch; and it holds only what a library may. Mesa checks the signature itself (`rust/mesa-core/src/library/signature.rs`): only an SSH key that needs a touch counts, and only when the signature says there was one.
- A version that fails is skipped, the last good one stays, and a later good one covers it. Three things cannot be covered, as the commit stays in the line after the last good version: a merge commit, an author nobody can place, and an author who is not in `people`. Mesa never merges such a change. When someone does it outside Mesa, the company sends a new invitation from a good version, and Mesa says that it starts the library again.
- A Skill may not grant itself tools, run a command as it loads, bring hooks, a plugin or a server, hide a file, or take the name of one Mesa ships.
- A session or a bot may draft a proposal; a person sends it, and another person approves it.

### Roles

- The `people` file names each account by the host's lasting id, with a role and a public key. `library/roles.rs` is the one table of which role may do what.
- **Admin:** people, roles, settings, and approves everything. **Approver:** approves, all of it or only Skills, bots or notes. **Member:** uses and proposes.
- Each Mac compares the files of a version with the last good one's and refuses an approval outside the approver's part. The host's own limit by folder is a help and not the lock: on GitHub a change to a folder whose only code owner wrote it merged with the approval of someone who does not own the folder.
- A change of `people` is written by one admin and approved by another. A person may change only their own line, for a new key, and never their own role.
- There is always an admin with a key: a version without one is refused.
- **A role does not hide anything.** Whoever can open the library can read all of it. What only some may see needs a library of its own.

### The first admin adds the second, with no exception to two people

1. The person who starts the library is its only admin. Their own changes wait, as nobody else can approve one.
2. They invite the second person at the host. That person makes their own approval key and sends the request to be an admin themselves.
3. The first admin approves it. Two people took part: the one who asked and the one who approved.

Only while there is one admin may a person who is not in `people` ask for more than Member, and nobody already in it ever may. From the second admin on, every change of a role needs two admins.

What a stolen account could do in the time of one admin:

| Stolen | Result |
| --- | --- |
| The first admin's account at the host, without their key | Can invite, and switch the host's rules off. Nothing reaches a Mac, as nothing is signed. |
| The invited person's account | Can ask to be an admin with the thief's own key. The first admin's approval is what stands in the way, so the approval must show a short code of the key, to compare with the person by voice. If it is approved, the thief can approve what others propose, and still not their own change while the host's rules are on. |
| The first admin's account and key | Everything, as with any approver's key and two accounts. |

## Consequences

- A stolen push right, or a stolen approval key, changes nothing while the host's rules are on. An approver's key together with accounts at the host changes everything.
- After a theft, two people take the key out of `people`; if the thief was quicker, the administrator gives each Mac a good version as its new first one.
- Everyone needs an account at the git host, and the company a plan whose private repositories have rules.
- The author of a commit is a claim. The Mac can compare it with the approver only because the host lets nothing else into the main branch.
- Taking someone out of `people` ends what they may propose and approve. Their account at the host and device management are closed apart from it.
