# ADR-0042: A company library is a git repository that a profile reads and never writes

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

### Two ways to approve (2026-12-22)

The owner of the project decided this after the signed way was built. It wins over what is below, which is now the add-on.

- **Pull requests, the default.** A change is a normal pull request at the host, made there, with git, or by Mesa. The company's own rules there say who approves. What is merged into the main branch reaches every Mac by itself, with no key, touch or role in Mesa.
- **Signed approvals, an add-on**, started with `mesa library start --signed`: everything below about marks, keys, roles and taking back. It is used in a terminal: the app shows its Skills and lets a person make an Own copy, and has no screens for keys, people or approving.
- **Moving to signed approvals later** is a new library, not a switch: start a signed one with the same Skills in it, and invite everyone to it. A switch in the running one would be a merge that changes how merges are trusted.
- **What the default trusts: whoever can merge at the host, or switch its rules off, can change a Skill on every Mac.** That is one administrator, or one stolen account with such rights. A company that does not accept this uses signed approvals.
- In both, each Mac takes only the main branch of the library it joined. It never goes back or sideways after a force push, nor by joining again with the same invitation, and it refuses a version that breaks the content rules. It keeps the version it has, and says why in `mesa library status`, `mesa doctor` and once in the Inbox, as the host shows that version as merged (`library/versions/merged.rs`).
- **The first version fixes the way.** The invitation names it by its commit id, and it is signed when that commit, or any before it, holds the file `people`. So the way needs no setting of its own, no merge changes it, and an invitation to a later commit of a signed library does not make it a default one. Each Mac keeps the way it joined with, and a state that does not say is signed, the stricter one (`library/way.rs`).
- In the default way only `skills/`, `library.yaml`, the files `bots/<name>.json` and the Markdown files under `vault/` are read. The rest of the repository is the company's, so a README, a workflow or a link there does no harm. A file name that is not UTF-8 refuses the version wherever it is, as the list of files then does not read. A version's number is its place in the main branch since the first one.
- Mesa asks the host for a rule that wants one approval, and starts the library without it too, as a private repository on a free plan has no rules. Whoever started it then reads so for as long as it is true. The check sees whether a rule asks for an approval, and not who may pass it by.
- Who approved a version and the link to its pull request come from the host, are shown, and decide nothing. A version is shown with an approver only when each commit since the last one has one: an approval of exactly the text that was merged, given before it was, by someone who could merge it. Else Mesa says that there is no approval it could confirm, before the repository's own words: somebody may have approved all the same. Where the host has no rules, someone who can push may still make those words misleading, by pointing a pull request at another branch or merging by hand. And "approved by X and Y" can stand over several changes that each approved one of. It is there to find the pull request, not to prove who approved.
- The app shows a refused version, and a missing approval rule, for as long as it is so, in Settings and in the company's tab of the Skills. An invitation that replaces a library's owner is refused in the app and typed in a terminal.
- What a session wrote into an Own copy is shown whole before a person can use it, beside the text this Mac uses and not beside main, which may hold what this Mac refused. It gives an id of both, and Mesa puts in use only what still has that id. The same goes for what was written into the folder of a copy that is in use already: the app neither saves over it nor takes it along unseen. In a terminal the id is not asked for.

### Bots (2026-12-22)

A bot runs by itself and spends its person's plan, so what an approval lets through is less than for a Skill (`library/bots/`).

- A company's bot is one file, `bots/<name>.json`, as `mesa bots export` writes it. `suggested` in `library.yaml` names the ones the list shows first. Other files in `bots/` are the company's own.
- A person installs one from exactly the text they read (`--seen`). It starts with every rule off, in the permission mode that asks, with nothing of whoever made it.
- Mesa keeps the library's text of each part that a person was last given or answered, and the part as it was here right after. So it knows what the company changed since, and what the person did. The purpose, the goals, a rule's words and the lessons change by themselves where the person had not changed them. What the person changed stays, and the newer one is offered.
- **A new or changed rule, a check-in, a Skill, the agent, the model and the effort wait for the person's yes on their own Mac**, and so does a goal that would wake a bot that has none to work for. A new rule arrives off. A yes names exactly the two texts that were read. A rule that is on is never taken away.
- A field this Mesa does not know counts as widening. It waits, and cannot be put in.
- New words can still have a rule that is on do something else, with the access its person gave it. This is what an approval of a Skill can do too.
- A bot taken out of the library stays, as its person's own, and they are told.
- A person proposes one by naming each part and each lesson. Mesa ticks nothing by itself and shows the file that would leave the Mac. A session may draft that, and cannot install, accept or send.

### Notes (2026-12-22)

A note is text that an agent reads, so whoever can merge can try to instruct every session with one (`library/notes/`).

- A note is a visible `.md` file under `vault/`. Other files there are the company's own. A link in place of a note, one larger than 512 KB, one that is no text, or one whose properties are too large or too deep to read quickly refuses the version.
- Mesa reads notes from its git copy, whose files it checks by their names, and not from the version's folder. So a session that writes to that folder changes nothing that is read.
- A path says whose a note is: `org:` is the company's. Between equal results the person's own comes first. A company note's links lead to company notes only, and one with the name of a person's note takes no place of it.
- **It reaches an agent as data**: with the company's name, a sentence that says so, and as text in a fence it cannot end. Characters that do not show are left out. This lowers the risk and does not end it: an agent can still believe a note, as it can any text.
- Nothing in Mesa writes there. A save to `org:` is refused, and a change is a proposal a person sends after reading every line that would leave the Mac. It is built in the git copy, so neither vault changes.
- The Decision model's advice does not use them, as that would send them to its provider.
- Mesa does not follow how a proposed note stands; the pull request does.

### By the managed config (2026-12-22)

The managed config can name the library, by the same invitation, and the profiles that are in it (`library/company.rs`, ADR-0043). It may do what an invitation alone may not: put another library, or another first version, in the place of the one a profile is in, without its person's yes. Whoever writes that file already decides the rules on the Mac. The new library passes every check first, and one that does not leaves the old version in use, from which nothing new is taken.

### At Bitbucket (2026-12-22)

The default way works at Bitbucket Cloud too, through `twg` (`library/host/bitbucket.rs`). Signed approvals do not: they stand on GitHub's rules for tags, and a signed library there is refused.

- twg reads the rules of a branch and cannot set them, so a person sets the approval there. Mesa says what to set for as long as it is not so.
- Mesa says that an approval is asked for only when all four are in force for the branch main: nobody writes to it directly, a merge needs an approval, a later push takes the approval away, and merge checks are enforced, which is on the Premium plan. Without the last Bitbucket warns and merges all the same. A rule for a type of branch, and not for a name or a pattern, counts as none, and one that lets someone write counts against it.
- twg needs an Atlassian account with a Jira or Confluence site, and a token for Bitbucket beside that sign-in. An account that has Bitbucket alone cannot sign in, so such a company cannot use this. Mesa says which of them a Mac lacks.
- Bitbucket gives an approval no commit. An approver is named only when Bitbucket's log of the pull request shows the approval after the last commit arrived and before the merge, by someone who neither wrote the pull request nor pushed that commit. Bitbucket has no rule against the last: who pushes to another's branch can approve it, and the merge goes through. Bitbucket does not say whether they could have merged.
- The moment of the merge is the first update in that log that says MERGED, as twg gives none with the pull request (2026-12-23). When that moment, a commit's or an approval's cannot be read, or somebody approved again after the merge, nobody is named.
- That log begins when the pull request is opened, and counts who opened it as who brought the commit it had then. So someone who pushed that commit before, for another to open the pull request, can be named as its approver.
- twg 1.6.0 lists a call for the pull requests of a commit, which nobody has tried. Mesa does not use it: the 25 newest merged ones are read, and an older one is shown without its approver.
- A partial batch uses the same read as Reviews (ADR-0024). Mesa asks for activity only for the pull requests it received. The library keeps their links even without activity, and `missing` in the JSON of `join`, `take`, `status` and `history` says in one line what could not be read (#1722).
- Bitbucket keeps the branch of a declined pull request. When a newer proposal takes the place of an older one, Mesa removes the older one's branch, only when it has the name Mesa gave it and still ends at the one commit Mesa sent.
- A new repository is made each time, and used only when Bitbucket says it is private.
- Git uses the person's own sign-in there, by HTTPS or else by their SSH key. Commits carry `<account>@bitbucket.invalid`, as Bitbucket has no address that names nobody's mail. A merge commit or a squash that Bitbucket makes has the person's own address all the same, and a fast forward does not.

**Tried on 2026-12-23**, with one account and twg 1.6.0: a private repository with Skills became a library, was joined on a second home, changed by a merge commit, a squash and a fast forward, and left. Bitbucket took the commits' address, twg listed the newest merged ones first, and its answers had the form Mesa reads but for the moment of the merge. The fake `twg` of the tests now answers without it.

**Still open:** two people, so an approval by a colleague was only replayed from real answers; every rule for a branch, so whether the author's own approval counts there, whether an administrator gets round the rules, and the form of an answer that has rules in it; and what Bitbucket says to somebody whose access ended. An answer that does not read names nobody and claims no rule.

### A repository that has Skills already (2026-12-22)

- `mesa library look` reads its main branch in a copy of its own and changes nothing (`library/setup/found.rs`). It runs the content rules every Mac runs, so what it calls ready is what a Mac takes.
- **Where it is** (`library/setup/adopt.rs`): a pull request adds `library.yaml`, and the merge commit of the company's own team is what makes it a library. Mesa never writes to the branch itself. Only a private repository whose branch is `main`, with its Skills in `skills/` and never a file `people`, can be one in place.
- **A Skill that may not be shared is named under `leaves-out` in `library.yaml`**, and each Mac then passes over that folder. So the team's own use of it goes on, and its fault does not refuse the whole version. Nothing in such a folder is linked, shown or run.
- **By a copy** (`start --from`): the ready Skills go to a new private repository, without the old history. `.claude/skills` can only be copied, as a second place to read Skills from would be a second rule for what a Mac takes.
- Whoever gets the library can read the whole repository, so the guide names the copy for one that holds other code.

### Moving to another host (2026-12-22)

- The main branch is copied with its history to a new private repository (`library/setup/relocate.rs`). The commit ids stay, the first version's too, so it is the same library. The old one is left as it is.
- **An invitation may name another address only for the library the Mac is in**: the same first version, and a main branch that holds the version this Mac has (`library/setup/join.rs`). A repository without that version is refused, and so is a signed library.
- That proves the same history, and not who made the copy: whoever can read a library can copy it and add to it. So Mesa shows the old and the new address, says that it cannot check who sent it, and changes over only after the person agreed (`--new-place`). An invitation without that yes changes nothing.
- With a managed config the new file is the yes, as before.
- A Mac follows one address only. The old repository can be deleted once every Mac changed over; Mesa does not delete it.

### Who gets in at GitHub (2026-12-22)

- `mesa library access`, `find-people`, `give-access` and `end-access` read and set the host's own rights (`library/people/access.rs`); Mesa keeps no list of its own. In a signed library the rights follow the roles, so these are refused.
- An invitation by email joins someone to the organization, which can use a paid seat. Mesa says so and sends only after `--yes`. Such a person gets the organization's base permission and no right of their own to the library, so where that permission is none Mesa refuses, and says to add them by name once they are in.
- A personal account at GitHub has no right to only read, so `give-access` says that and invites only with `--can change`. After letting someone in Mesa reads at GitHub what they have, and says when it is not what was asked.
- `end-access` ends the person's open invitations too and then reads them again. When one is still open, names nobody or cannot be read, it fails and says so, though their own right is gone: Mesa calls nobody off the list on a guess.
- Bitbucket has no such call in `twg`, so the guide opens its page.

### Skills, bots and notes: two people, two locks, with signed approvals

- **The host** lets nothing into the main branch that a second person did not approve, administrators included, and a library is not started where it cannot.
- **Each Mac** uses a version only when its first version is the one it was given; its mark is signed with the approval key of someone who could approve when it was made; the signature is for its number; it follows the last good version in a straight line; each part of it was signed by the one of the library's people who wrote it, and that is not its approver, nor someone the approver added or set the key of, unless the approver is the owner; it is in the main branch; and it holds only what a library may, within the approver's part. Mesa checks the signature itself (`rust/mesa-core/src/library/signing/signature.rs`): only an SSH key that needs a touch counts, and only when the signature says there was one. A check that cannot decide refuses.
- A version that fails is skipped, the last good one stays, and a later good one covers it. Four things cannot be covered, as the commit stays in the line after the last good version: a merge commit, a commit nobody signed as its proposal, one by someone who is not one of the library's people, and one whose author's key changed before it was approved. Mesa never merges such a change. When someone does it outside Mesa, the company sends a new invitation from a good version.
- Marks of a kind are numbered without a gap, and one after a gap waits. So nobody adds one behind another, or jumps to a last number that no later one can follow. The Mac keeps the marks it has as they are, and takes nothing while one at the host does not arrive.
- A library starts only at a commit that itself brings a list of people, and at the newest such commit: any other names people who may have been removed since.
- A Skill may not grant itself tools, run a command as it loads, bring hooks, a plugin or a server, hide a file, or take the name of one Mesa ships.
- A session or a bot may draft a proposal; a person sends it, and another person approves it.

### Who proposes signs too

- The author of a commit is a name that anyone can type. So who sends a proposal signs it, with one touch: whose library, who they are, their words, and each file taken out and put in (`library/proposals/proposal.rs`). The signature is the last line of the commit's message. It names the difference and not the commit, because a host makes a new commit when it merges, and it counts for one version only.
- **Nobody approves a change from someone they added, or whose key they set**, as that could be themselves in a second account. The list says who that was, `member+<id>`, for good: another's yes to the person does not end it, someone removed comes back with it, and an owner who hands the ownership on is held to it too. The first list says so of everyone in it. The owner is the one exception, so that a small company whose owner added everyone is not stuck; the owner still never approves their own change.
- Where someone's key was set by an admin and nobody has confirmed it yet, Mesa says so beside their name, as the admin may hold that key.
- Everyone who proposes has a key, a Member too. Using what is shared needs no key and no touch.

### A person's own copy

- `mesa library change <skill>` makes a copy outside `library/`, in `library-drafts/`, and this Mac uses it in place of the library's, as it was when its person said so: what is written into it later is not in use until they say so again. A session may write a copy too: it is not in use until a person says so, and the Inbox tells them.
- `mesa library diff` shows the whole text of each file, with what is taken out and put in. A character that shows as nothing is written out, as `<U+200B>`, and a comparison that does not add up to both texts is refused. The library's side comes from git and not from the version's folder, where a session could write the same line into both sides and so hide it, and Mesa works out the name of each object again, as git reads one that was written under another's name. It gives an id of both sides, and `propose` asks for it: a copy or a library that went on after a person read them is not sent.
- What every Mac would refuse is refused before it is sent. So is a text that looks like it has a key in it, as whoever can open the library can read it for good, taken back or not. That is a list of known patterns, and a key of another form passes.
- A copy made from an older text is not sent, as it would take out what others changed since. A copy goes away by itself once the library has its text, and out of use when the library's text changes otherwise, as what it was made from may have been taken back.
- Every file of a Skill is text. Nobody could see what they approve in another.
- When nobody may approve a change, nothing is sent, and Mesa says who could be added.

### Approving

- `mesa library proposal <n>` shows the whole difference between what every Mac uses and what it would use, read from git alone, with every change that was merged before and is not signed yet: one signature answers for all of it. It gives an id of that difference, and `approve` asks for it. A session cannot approve or send back.
- Before anything is merged, this Mac asks of the change what every Mac will ask of the version, so one that no Mac would take is refused first. A change whose text changed in main since it was sent goes back to its author.
- The host merges first, as a rebase makes a new commit and the mark names it. Mesa then checks that this commit holds exactly what was read, right after the main branch it was read with, and only then asks for the touch. A merged change without a signature reaches no Mac, stays in `mesa library proposals`, and is signed by approving it again.
- Sending back takes a sentence, closes the pull request, and tells the author in their Inbox. An approver's Inbox names each proposal once. Both come with the look the app makes every few minutes.

### The history, the Audit log and who cannot go

- `mesa library history` reads versions and changes of roles from the signed marks each time, not from what this Mac wrote down. The time of a version is what its signer's Mac said.
- `mesa library take-back <skill> --to <n>` shows the difference and an id first, and signs only with that id. Who may not take back asks for it: `mesa library change <skill> --at <n>` makes their Own copy of the older text, which they propose.
- What a person does and what their Mac takes or refuses goes to the Audit log as `library.*` events (docs/audit-log.md), with ids, names and codes only.
- Every file of a version is text, a note's and a bot's too, and every file name shows as it is. One that does not is refused on each Mac, as nobody could see what they approve.
- Someone whose change is merged and not signed cannot be removed, or get a new key, without `--anyway`: with their key gone no Mac could take that commit, or any version after it, and the library would have to be started again.

### Taking back: one person

- An approver or an admin takes a Skill, bot or note back alone. The mark `approved-<n>` then sits on the last good version's own commit, and its message names the item and an older approved version. It holds no text, so what comes back is byte for byte what was approved.
- Main still has the text that was taken back. Each Mac holds the item at the older one until a change that touches it leaves nothing of what was taken back in it, under any name or mode, and refuses a version that brings such a text in elsewhere. An approver would see only what a change does to main, so Mesa compares a proposal with what the Macs use. One person alone never brings a text back that was taken back (`library/versions/ledger.rs`). After several taken back in a row a Skill can stay at its older text for longer than it has to, which is the safe side.

### Roles: one person, in marks of their own

- **Owner**, exactly one: all an admin may do, and alone removes or lowers an admin or hands the ownership on. **Admin:** people, roles, settings, and approves everything. **Approver:** approves, all of it or only Skills, bots or notes. **Member:** uses and proposes. `library/people/roles.rs` is the one table of which role may do what.
- An admin adds people and makes approvers and admins alone. **Until the owner or another admin confirms it, someone an admin gave such a role approves nothing and confirms nobody**; the rest of the role works at once. The list says who gave it, `approver?<id>`, and when that admin waits too, who gave theirs: none of them may confirm it. Moving someone up, or setting another person's key, counts the same. A role the owner gives needs no other yes.
- A yes is a yes to the person and to the key in the list, so Mesa shows the key's short code to whoever says it, to compare with that person, and asks for that code and for the role they mean, as either may have changed since they looked. A role mark names the newest mark of a version there is, a refused one too, so an approval that was there before the yes never counts.
- The host asks two people for everything on main, so roles are not kept there: the first version holds the first list in the file `people`, which no later version may change, and each change of roles is a signed tag `roles-<n>` on the first version.
- **Such a mark can hold nothing but roles.** It has no files. Its message is the mark it follows, the newest version when it was made, and the whole new list of people, and one line that is anything else refuses it all.
- Each Mac takes it only when its signer had the right to every line that changed (`library/people/role_change.rs`). Nobody changes their own role. Everyone may replace their own key.
- It holds for the versions after the one it names. So what someone approved before they were removed stays, and nothing they sign later counts, under an unused older number either. One that names a version that is not there holds from the change before it.
- The host's part: nobody moves or deletes a mark, or makes a tag below such a name: `approved-7/x` would keep `approved-7` from being made. Who may make one is left to each Mac's check: a list of names at the host would be a second table of roles, to be changed with every role. So someone with write access can add marks that no Mac takes, and `mesa doctor` then names them. Its limit by folder is a help and not the lock: on GitHub a change to a folder whose only code owner wrote it merged with the approval of someone who does not own the folder.
- The owner and every admin are told at once in the Inbox of each change of roles, with who made it. Where Mesa cannot tell who is signed in, it tells them too.
- **A role does not hide anything.** Whoever can open the library can read all of it. What only some may see needs a library of its own.

### The key

- Each person makes one on their own Mac, in the Secure Enclave, where it cannot be copied out and signs only after a touch. It uses what macOS brings for SSH (`library/signing/own_key.rs`), and stays when a library is left.
- Mesa looks the key up in the Secure Enclave each time it shows or uses it: it asks for a finger there, and it is the one in Mesa's files. An agent could write those files, and make a key that asks for nothing.
- Its public part reaches the admins as a comment on the first version's commit, whose account the host vouches for. An admin of the repository can change a comment, so whoever puts the key into the list compares its code with the person first. The code is 60 bits of the key's hash: too many to find another key with the same one.
- Mesa checks a change by the rules every Mac goes by before it asks for the touch, and sends it as a new tag, so of two changes made at once the host takes the first.

### Starting one

- `mesa library start` makes the private repository and its rules, and reads the rules back: an approval by a second person for all of main, dropped when the change changes, with nobody let past. The rules are made before the first version is sent, and put in force after it, as they would keep it out. A plan without rules for private repositories, a rule that lets someone past, or a repository that is public or has files, starts nothing.
- The rights at the host follow the roles: administrator for the owner and admins, write for the others. Each change of a role sets them after it. It goes by the account's lasting id and not by its name, and looks again after a removal, as a team may still let someone in. What Mesa could not set it says, with who can, and `mesa library people` shows an admin where the two do not agree. On a personal account GitHub has no administrators but the owner of the account.

### The owner

- Handing on takes two marks: the owner offers it to an admin, and that admin accepts, by which the old owner becomes an admin and every other offer ends.
- When the owner has left or lost their key, the company starts the library again: a new first version with a new list of people, in the same repository, and a new invitation that each person agrees to once (with device management, a new start in the managed config). No Mac asks the host who runs the company's account. GitHub can probably say so for an organisation; Bitbucket's documents do not say that a member may ask; and it would be a way in for a stolen account.
- Such an invitation is the one worth forging. Mesa shows it unlike a first one: it names the library the person is in, its owner now and the new one, says that it cannot check who sent it, and goes on only when the new owner's name is typed.

### What is left open

- **The owner alone, or two admins together, can still approve their own change** by a second account. The owner needs nobody for it: they add the account and approve what it proposes. One admin alone cannot, unless an honest yes makes an approver of their second account without comparing the key. An approval signed before the yes but shown only after it counts, as its signer could sign it again by then. The owner and the admins are told of each role and each yes.
- A Mac that joins later sees only what the host shows it. A host that hides the newest marks shows it an older library, with the people of then.
- The start with one person is safe: the owner makes admins and approvers alone, and a Skill, bot or note still needs a second person. The owner's account without their key changes nothing on a Mac; with the key it is everything.

## Consequences

- In the default way, whoever can merge at the host can change a Skill on every Mac, and Mesa adds only that no Mac goes back or takes what no library may hold. The rest of this list is about signed approvals.
- A stolen push right, or a stolen approver's key, changes nothing while the host's rules are on. An approver's key together with accounts at the host changes everything.
- After a theft, an admin takes the key out alone, or the owner when it is an admin's. When it is the owner's, the company starts the library again.
- Everyone needs an account at the git host, and the company a plan whose private repositories have rules.
- The name on a commit proves nothing, and Mesa shows the person whose key signed the proposal in its place.
- The key behind Touch ID was tried on one Mac: macOS asked for the finger, and Mesa took the approval. Not tried: a Mac without Touch ID, and whether the prompt also takes the Mac's password, which an agent could not type but a person who knows it could.
- Removing someone ends what they may propose and approve. Their account at the host and device management are closed apart from it.
