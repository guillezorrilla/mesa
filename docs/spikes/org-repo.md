# Spike: a company library in a git repository the company owns

Date: 2026-12-21. Issue: #1388, epic #1378. No code shipped: the prototype lived in a scratch copy of main at a99181f8. Every name in the examples is invented (Lantern Cove; Ada, Bo, Cy and Eve). "The library" here is the Company library, not the Skills Mesa ships.

## Outcome

- **The term is Company library**: the Skills, the list of bots and the notes a company shares, in a private git repository it owns. It is optional, and nothing of it shows until someone starts or joins one. People see Propose, Approve and What is new, never git.
- **Skills reach everyone by themselves.** A person proposes a change in Mesa, a colleague approves it in Mesa, and each Mac takes it within minutes. No new Mesa, nothing to press.
- **The approval is the safety gate, and it has two locks.** The repository lets nothing into its main branch that a second person did not approve, and the approver's Mac signs the exact version. Every Mac checks both before it uses anything, so a stolen push right alone changes nothing. Lock one needs a paid GitHub plan for a private repository, so Mesa starts a library only where the host has those rules.
- **Bots are a list**, some suggested. A person installs the ones they want, and none runs by itself until its person switches it on.
- **One mechanism with or without device management.** A Mac needs two values: the repository's address and the id of its first version. They come from the managed config or from an invitation link. (`managed-config.md` expected a pinned commit there alone; the pin is now the first version, and an invitation may carry it too.)
- **A company needs Skills first, then bots, then notes.** Guardrail patterns and Automations are better left out of the repository.
- **Git is the right base**, with one real cost: everyone needs an account at the company's git host.
- **Proven later** (#1526): a real GitHub repository with its rules, on a free public one ([below](#on-a-real-github-repository)). An approval key behind Touch ID, on one Mac ([below](#a-key-behind-touch-id)). **Not proven:** private repositories on a paid plan.
- **Changed since:** `approvers` became `people`, with four roles; roles change by marks of their own, and one person takes a change back. Since 2026-12-22 a normal pull request at the host is the default, and the two locks here are an add-on, signed approvals. ADR-0042 is what holds.

## What a company needs first

| Part | Verdict | Why |
| --- | --- | --- |
| Skills | **First** | The owner's priority. They work in every agent, need nothing from the person, and a bot is of little use without the Skills it names. |
| Bots | **Second** | The owner's priority. `mesa bots export` and `import` already make and read the file; the list and the updates are new. |
| Company notes (the org vault) | **Third** | Useful, but a Skill can carry the facts it needs meanwhile. It touches search, read and context. |
| Guardrail patterns | **Left out** | They are a rule, and rules hold in every profile and belong in the managed config. The Guardrail reads what Mesa sends (`mesa send`, `mesa run`), not what an agent types in its shell, so a company pattern would promise more than it does. The agents' own managed settings stop a command. |
| Automations | **Left out** | One names a project and a session of one person's Mac. A bot's rules are the same thing in a form that travels. |

The Decision model, asked which to build first: Skills with propose and approve 0.98, delivery alone 0.01, defer 0.01, the bot list 0, notes 0 (jev-1.13.0, accepted).

## A git repository or a folder that device management syncs

| | Git repository | Folder synced by device management |
| --- | --- | --- |
| Review and history | Each change has an author, an approver, a reason and a diff, and can be taken back. | None of its own. The administrator replaces the files. |
| Who can improve it | Anyone in the company, by a proposal. | Only who runs device management. |
| Signing | Each approved version can be signed by a person, and each Mac can check it. | The package is trusted because device management delivered it. Nobody can see who agreed to its content. |
| Speed | Minutes. | When device management next checks in, often hours. |
| Offline | The last approved version stays on the Mac. | The same. |
| What a person can change locally | Their copy is their own file. Mesa makes it read-only and puts each new version beside it. An admin or a determined person can still edit it. | Root can own the files, so only an admin can edit them. |
| Without device management | Works, by invitation. | Does not exist. |

The folder wins on one point, files a person cannot edit. That matters for rules, which are in the managed config already, and not for help such as a Skill. So: **rules in the managed config, help in the repository.**

**Is git the wrong base?** No. A shared bucket with signed files would also deliver, but it has no accounts, no proposals, no enforced second person and no history, and Mesa would have to build all four. What git costs:

- Everyone needs an account at the git host, also to read. For a company of engineers this is there already; for others it is the one step Mesa cannot take away.
- Each host has its own way to propose and approve. GitHub comes first, through `gh`, which Mesa already uses. Bitbucket is later.
- News comes by asking every few minutes, as there is no server to push it.

**What exists already.** Claude Code can take plugins from a company's own marketplace, a git repository its managed settings name, pinned to a commit ([reference](https://code.claude.com/docs/en/plugins/marketplace-reference)). A company that uses only Claude Code and only wants to hand out Skills can use that today. It has no proposals from people, no bots, and nothing for Codex or Antigravity.

## What is in it

```text
library.yaml                    version, the company's name, suggested: [tide-watch]
approvers                       who may approve: a name and a public key on each line
CODEOWNERS                      the same people by their GitHub name, for GitHub's rule; Mesa writes both together
skills/<name>/SKILL.md          a Skill, as everywhere
bots/<name>.json                a bot, the file mesa bots export writes
vault/                          company notes, in the vault's own layout
```

(The hand run called the first file `org.yaml`.)

On each Mac, each approved version is a read-only folder in the profile, `library/<n>/`, and `library/current` is a link to the one in use. A project's Skill links go through `current`, so a new version reaches every project by moving one link. The last few versions stay.

## Who may approve, and how it is checked

**Who.** The people in `approvers`. Nobody approves their own change. Adding or removing an approver is a change like any other: one person proposes it and a present approver approves it. Everyone who can propose is whoever the company gives write access to; the main branch and the approval marks stay closed to them.

**What Approve does.** Ada opens Bo's proposal in Mesa and sees who sent it, why, and the difference in full, with hidden characters shown. She presses Approve. Behind that, Mesa:

1. approves the pull request at the host as Ada, and merges it as one commit;
2. compares the result with the last approved version. If it holds anything Ada was not shown, Mesa shows the whole difference and asks again;
3. signs a mark, `approved-<n>`, on it with Ada's approval key, and pushes it.

**Lock one, the repository.** On GitHub, Mesa sets these when it creates the repository:

- Changes to main only by a pull request with one approval from a code owner (the approvers), with old approvals dropped when it changes, and approval by someone other than the last person to push. GitHub does not let an author approve their own pull request ([docs](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/approving-a-pull-request-with-required-reviews)).
- No bypass, administrators included. By default a branch protection rule does not apply to administrators ([docs](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)).
- Only approvers may create `approved-*` tags, and nobody may move or delete one.
- For a private repository these need a paid GitHub plan ([docs](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)). Without them one approver could put another's name on their own change and approve it, and no Mac could tell. So Mesa checks the plan first and does not start a library there.

**Lock two, each Mac.** Mesa takes a version only when all of this is true:

1. The first version is the one the Mac was given, by its commit id.
2. The mark has an SSH signature of someone in `approvers` **as the last good version had it**, so a change cannot let its own author in. No other kind of signature counts.
3. The signature is for this number, and not an old one used again.
4. It comes after the last good version in a straight line.
5. Its approver is the author of none of the commits since then. Since #1526 each of them is signed by who proposed it, and nobody but the owner approves a change from someone they added (ADR-0042).
6. It is in the repository's main branch, so lock one also let it through.
7. It holds only what a library may hold (below), looked at in the files as unpacked and not as committed.

A version that fails is skipped, the Mac stays on the last good one, and `doctor` and the library's screen say why. A later good version covers it, so a mistake is mended by one more change and a bad mark does not stop the ones after it. Mesa uses only the newest good version, not each on the way.

### Which trust, and why not the others

| | What it means here | Verdict |
| --- | --- | --- |
| Pinned commit | The managed config names each new commit. The safest, and every improvement would wait for the administrator to deliver a file. | Only for the first version. |
| Signed approval | An approver signs each version. | **Chosen** for everything in the library. |
| Fingerprint approval on each Mac (`projects/trust.rs`) | Each person agrees to each change. The owner wants nothing to press, and 40 people pressing yes is not a review. | Kept for what starts by itself: a bot's schedule and what widens it. |

If Guardrail patterns or Automations are ever added, they follow the same rule. A pattern may only add a stop, never remove a built-in one, and would hold in every profile. An Automation would arrive switched off and need the person's yes for its exact text, by fingerprint.

### What a person sees before something new runs

For a Skill, nothing stops: a notice says what is new after it arrives. The approver's look was the check. So a shared Skill may hold less than one's own, and Mesa refuses a library version when a Skill has:

- frontmatter other than `name`, `description`, `license`, `compatibility` and `metadata`. Claude Code's `allowed-tools` lets a Skill skip permission prompts, also "in a folder you've never trusted", and `hooks` run commands ([docs](https://code.claude.com/docs/en/skills));
- a command that runs while the Skill loads: `!` before backticks, or a block that opens with three backticks and `!`;
- a hidden file, such as `.claude-plugin/`, `.mcp.json` or `.gitattributes`, a link, or a submodule;
- the name of a Skill that Mesa ships.

A script in a Skill is allowed, and shown in full to the approver. The agent runs it under the person's own permission settings. This is not a wall: **a Skill is instructions, and an agent that skips permissions does what they say.** An approver should read one as they read code.

### What a thief could do

| Stolen | Result |
| --- | --- |
| A right to push | Can open proposals. Main refuses the push, and a mark not signed by an approver is refused by each Mac. Bad marks are skipped. |
| An approver's account at the host | Can approve there, but cannot sign. Nothing reaches a Mac. |
| An approver's key, with a right to push | Cannot get anything into main while the host's rules are on. If an administrator turned them off, it can approve anything, with a forged author. |
| An approver's key and their account | Can approve a proposal that someone else's account opened. With two accounts, everything: instructions on every Mac in minutes. |
| An administrator's account | Can switch off lock one. Still needs a key. |
| The author's name on a commit | Is a claim and not proof. Since #1526 who proposes signs the change too, and check 5 takes the author from that signature (ADR-0042). |

After a theft, one person proposes to remove the key and another approver approves. If the thief was quicker, the administrator picks a good version as the new first one: in the managed config, or in a new invitation that each person opens again. A company that wants more can ask for two approvals; that is left out until one asks.

**An agent runs as the person**, so on an approver's Mac it could use a key that lies in a file. The approval key must need a touch (Touch ID or a security key), or the second person is only a second Mac. [Tried on one Mac](#a-key-behind-touch-id).

## Improving what is shared

**Propose.** On a company Skill, Change makes a copy that is the person's own. Their sessions use it at once, marked "yours", so they try it before they send it. Propose to Lantern Cove then shows the exact difference, the reason they typed, their name, and nothing else: that is all that leaves the Mac. A text with a key in it is refused by the check the Guardrail has (`decisions/guardrail_patterns.rs`). The person presses Send. When the change is approved, their own copy goes away.

**A bot or a session may draft, and only a person sends.** `mesa library draft` puts a proposal in the Inbox, where the person reads, changes, sends or drops it. Sending and approving are refused inside a Mesa session, as `mesa projects trust` is today. That stops an agent by mistake, not one that works around it; the second person and the touch are what stop that.

**Approve, or answer.** Approvers get an Inbox notice. They approve, or send back with a sentence that reaches the proposer's Inbox.

**Everyone gets it.** While the app is open it asks the repository every five minutes, and once at each start of a session without waiting for the answer. So with the app open everyone has the change within minutes. With it closed, the first session may still start on the version before. A session that is already running should have the change the next time it loads the Skill, and a new Skill appears at the next start.

**Take back** is a proposal with the old text, made with one press and approved the same way. Meanwhile anyone can switch a Skill off on their own Mac at once.

**What is new.** One Inbox notice for each arrival, in the proposer's words: "Tide check: say the margin too. From Bo, approved by Ada." The library's screen keeps the list. A proposer is told when their change is in, and who took it is not known.

**Counting use.** Recommended: count nothing for the company. Mesa can show a person how often they used a Skill on their own Mac, which stays there. No list of people, no table of who proposes most. A company with the audit log (#1384) has the work profile's sessions there, and Mesa makes no report of people from it.

## Bots

**Built since** (#1527), as ADR-0042 says: `mesa library bots`, `install`, `improvements`, `accept`, `leave-out` and `propose-bot`. The cost of a run is not known, so the list only says whose plan it is.

**The list.** New bot shows Lantern Cove's bots, the suggested ones first, each with its purpose, what wakes it, the Skills it needs and what it costs to run if that is known. Install shows the whole file and makes the bot. None appears or runs by itself.

| Goes along (`bots/bot_file.rs`) | Never |
| --- | --- |
| Name, purpose, goals and milestones | Its memory, chats, reports and readings |
| Rules and check-ins, switched off | Permission mode and budget: the person's own |
| Agent, model and effort | Keys, Connections, Slack, who may ask it |
| The names of its Skills, which come from the library | Project paths and the profile's name |
| Lessons the person picks | Everything else, as the file lists what goes and not what stays |

**What runs, and who pays.** An installed bot has every rule off and permission mode `ask`. Once its person switches a rule on, it runs on that Mac while it is awake, with that person's sign-in, plan and access. Ten people with the same daily bot are ten runs and ten bills. The list says so; a bot that should run once for a team belongs on one Mac. A weekly budget (`budgetUsdPerWeek`) is there already.

**When the company improves it.** Mesa keeps the version a bot was installed from, and compares three texts field by field: that one, the person's, and the new one.

| Field | The person had not changed it | The person had changed it |
| --- | --- | --- |
| Purpose, goals, a rule's words, lessons | Changes by itself, from the bot's next session, with a notice | Stays theirs; the notice offers the new one |
| What makes it run more, reach more or cost more: a new rule, when a rule runs, check-ins, a Skill, agent, model, effort | Waits for the person's yes. A new rule arrives off. | Stays theirs |

**More rights than before.** A file cannot ask for a permission mode, so rights never come with an update, and the second row always waits for a yes. New words can still make a rule that is switched on do something else, with the access its person gave it. They pass the same approval as a Skill the bot uses, whose words also change by themselves, so asking for one and not the other would protect little. Mesa shows the change, and the owner may choose to ask instead (see the choices). Memory is never touched, apart from lessons.

**When the company removes a bot** from the list, installed ones stay and are the person's own.

**Proposing a better bot** is Propose on the bot. Two things the hand run showed: `mesa bots export` writes only the lessons it is given, so Mesa must add the ones already shared or the proposal deletes them; and the person's own times go along unless they are left out. So Propose ticks nothing by itself: the person picks the fields.

## What else is worth sharing

| Thing | When | Why |
| --- | --- | --- |
| Bot lessons | **First**, with bots | They are the best part of the loop, and already a field of the file. The person picks each one. |
| Saved prompts | Later | Easy (`prompts.json` is a list), and a Skill does the same and can be found by the agent. |
| Commit and pull request recipes | Not here | `git.commitMessageRecipe` and `git.pullRequestRecipe` can be managed, or sit in the project's `mesa.yaml`. |
| Project settings | Not here | `mesa.yaml` is in the project's own repository and is shared with it (ADR-0013). |
| Review voice | No | It is how one person writes. A company style is a Skill. |
| Bot templates | No | A shared bot is the same with one format less. |

## Which profiles

- **Rules hold in every profile.** They are in the managed config. The Company library holds no rule, so it needs no reach into a personal profile.
- **The library is seen only in the profiles it is joined to**: `library.profiles` in the managed config, the same names as `audit.profiles`, or the one a person picks when they accept an invitation. Its Skills, bots and notes are not in any other profile.
- So where a managed config names the profile, a company Skill is used, and its use recorded, only in the work profile, which is where the company's records come from. An invitation cannot join another profile there. Without a managed config there is no audit log, so an invitation may join any profile, and the screen suggests one for work.
- A person may switch a single company Skill off for themselves. It is help, not a rule.

## Reading the company's notes

ADR-0011 and ADR-0012 gave each session a vault server. Since ADR-0031 a session uses `mesa vault search|read|context`, so the second vault needs no mount and no new permission: the commands answer from both.

- **A path says whose it is.** `org:wiki/harbour-limit.md` is the company's; one without a prefix is the person's. `mesa vault read org:<path>` applies the same Vault scope to the library's `vault/`.
- **Search ranks both in one list** by today's rule: every word, then words in the path, then most words. Where two are equal, **the person's own comes first**, then the newest. A company note's date on disk is the date of the version, so without that step every update would lift all company notes to the top.
- **`--project`** gives the project's own notes, and company notes that name that project or none.
- **Context** gets a list of its own, `org`, of ten titles at most, and it is the first to be cut at the 8,000 bytes.
- **Mesa never writes there.** Every save goes to the profile's one vault, `org:` is refused as a place to save, and the files are read-only. The one way in is a proposal that a person sends.
- Company notes are evidence and not instructions, as every note is. They are left out of the Decision model's automatic advice at first, since that would send them to its provider.

**Built since** (#1528), as ADR-0042 says: the three commands answer from both, and `mesa library propose-note` sends one. A note's date is that of the commit that changed it last, so an update lifts only what it changed.

## Starting and joining

**An administrator**, in Settings, Company library:

| Step | What Mesa does |
| --- | --- |
| 1. Press Start a library, type its name, pick the GitHub organisation. | Installs `gh` and opens GitHub's sign-in if they are missing, checks that the plan has the rules, makes a private repository with a first version, sets the rules of lock one, and makes their approval key. |
| 2. Name at least one more approver and the people, by GitHub name. | Invites them at GitHub. **With one approver, that person's own changes wait for a second**, and the screen says so. |
| 3. With device management: copy three values (`library.url`, `library.start`, `library.profiles`) into the managed config. Without: copy the invitation and send it. | Makes both texts. |

**A person:**

| With device management | By invitation |
| --- | --- |
| 1. Accept GitHub's invitation, if they are not in the organisation yet. This needs a GitHub account. | 1. The same. |
| 2. Sign in to GitHub in Mesa, once, if `gh` is not signed in. Mesa installs `gh` when it is missing. | 2. The same. |
| Nothing else. | 3. Open the link in Mesa, see whose library it is, who approves, and that approved Skills will arrive by themselves. Pick the profile and press Join. |

- The invitation is `mesa://library#...` with the address, the first version's id and the name. It holds no secret and gives no access. **A stranger can make one too**, so the screen shows the repository's owner and says that joining lets its approvers send instructions to this Mac's agents.
- An approver makes their key on their own Mac with one press, which sends a proposal to add it.
- Without device management nothing is locked. A person leaves with one press: the Skills and notes go, and installed bots stay as their own.
- The guide that leads through this is #1524.

## The hand run

The "host" is a bare local repository, and each Mac is a folder with its own `HOME` and profile `work`. Ada and Cy are approvers. `$M` is the prototype's debug binary, about 60 lines over main: search, read and context also look in a second vault, and Skills in a second folder, both named by a test variable. Proposals and approvals were plain git, as below. The keys were files. `take.sh` is what Mesa would do every few minutes:

````sh
#!/bin/sh
# take <mac>: move this Mac to the newest approved version that passes every check.
set -eu
mac=$1; clone=$mac/clone; org=$mac/org
start=$(cat "$mac/start")   # from the managed config or the invitation
# Only SSH signatures count: git would take an OpenPGP one too.
git="git -C $clone -c gpg.format=ssh -c gpg.ssh.allowedSignersFile=$mac/approvers -c gpg.program=false -c gpg.x509.program=false"
$git fetch -q origin main 2>/dev/null || echo "  (offline)"
$git fetch -q origin 'refs/tags/approved-*:refs/tags/approved-*' 2>/dev/null || echo "  (a mark was changed; the ones here stay)"
at=$(readlink "$org/current" 2>/dev/null || echo 0)
check() {
  tag=approved-$1; new=$org/$1.new
  if [ "$at" = 0 ]; then
    [ "$($git rev-parse "$tag^{commit}")" = "$start" ] || { why="it is not the start this Mac was given"; return 1; }
    by="the start this Mac was given"
  else
    $git show "approved-$at:approvers" > "$mac/approvers"   # the list as last approved
    by=$($git verify-tag "$tag" 2>&1 | sed -n 's/^Good "git" signature for \([^ ]*\) with .*/\1/p')
    [ -n "$by" ] || { why="not signed by an approver"; return 1; }
    [ "$($git cat-file tag "$tag" | sed -n 's/^tag //p')" = "$tag" ] || { why="the signature is for another version"; return 1; }
    since="approved-$at..$tag"
    $git merge-base --is-ancestor "approved-$at" "$tag" && [ -n "$($git rev-list "$since")" ] && [ -z "$($git rev-list --merges "$since")" ] ||
      { why="it does not follow approved-$at"; return 1; }
    ! $git log --format=%ae "$since" | grep -qxF "$by" || { why="$by approved their own change"; return 1; }
  fi
  $git merge-base --is-ancestor "$tag" origin/main || { why="it did not go through the company's repository"; return 1; }
  ! $git ls-tree -r "$tag" | grep -Eq '^(120000|160000)' || { why="it holds a link or a submodule"; return 1; }
  ! $git ls-tree -r --name-only "$tag" | grep -Eq '(^|/)\.' || { why="it holds a hidden file"; return 1; }
  mkdir -p "$new" && $git archive "$tag" | tar x -C "$new"
  for skill in "$new"/skills/*/; do                        # the files as unpacked, not as committed
    file=$skill/SKILL.md
    [ "$(ls "$skill" | grep -ix 'skill.md')" = SKILL.md ] || { why="a Skill has no SKILL.md"; return 1; }
    ! sed '1d;/^---$/,$d' "$file" | grep -Eqv '^(name|description|license|compatibility|metadata):|^[ #]|^$' &&
      ! grep -Eq '!`|^ *```+ *!' "$file" || { why="a Skill would run something by itself"; return 1; }
  done
}
for n in $($git tag -l 'approved-*' | sed 's/approved-//' | sort -n); do
  [ "$n" -gt "$at" ] || continue
  if ! check "$n"; then echo "  approved-$n refused: $why"; rm -rf "$org/$n.new"; [ "$at" != 0 ] || break; continue; fi
  chmod -R a-w "$org/$n.new" && mv "$org/$n.new" "$org/$n"
  ln -sfn "$n" "$org/next" && mv -fh "$org/next" "$org/current"
  echo "  approved-$n: $($git log -1 --format='%s (%an)' "approved-$n"), approved by $by"
  at=$n
done
echo "  this Mac uses approved-$at"
````

It moves over each version on the way, where Mesa would use only the last. It does not look for the name of a Skill that Mesa ships.

### Start, and a session that uses both

```console
$ take.sh ada
  approved-1: Start the Lantern Cove library (Cy), approved by the start this Mac was given
  this Mac uses approved-1

$ $M vault search harbour limit --json        # cut to the paths, in order
"org:wiki/harbour-limit.md"  "wiki/harbour-walk.md"  "org:projects/tide-tables/harbour-gauge.md"
$ $M vault context tide-tables --json         # cut
"org":[{"path":"org:projects/tide-tables/harbour-gauge.md","title":"Harbour gauge"},{"path":"org:wiki/harbour-limit.md","title":"Harbour limit"}]
$ $M vault save note --title X --text y --path org:wiki/harbour-limit.md --project tide-tables --json
{"ok":false,"error":{"code":"usage","message":"a note goes under wiki/ or projects/<project>/, not org:wiki/harbour-limit.md"}}
$ $M vault read org:../skills/tide-check/SKILL.md --json
{"ok":false,"error":{"code":"usage","message":"vault path ../skills/tide-check/SKILL.md is outside the vault"}}
$ echo x >> org/current/vault/wiki/harbour-limit.md
permission denied
```

The first hit holds both words in its path. The other two are equal, and the person's own comes first. The profile `personal` was run without the library, and the same search found nothing.

`mesa skills sync` linked the company Skill into the project. The session was a real one, Claude Code 2.1.354 on Haiku, without the person's own settings and hooks, and with `mesa` on its `PATH` being the prototype:

```console
$ claude -p "The Old Pier gauge says 3.9 m tomorrow at noon. Is that safe for the harbour?" --model haiku \
    --setting-sources project,local --strict-mcp-config --settings '{"disableAllHooks":true}' \
    --allowedTools 'Bash(mesa vault search:*)' 'Bash(mesa vault read:*)' Skill
[Skill] tide-check
[Bash]  mesa vault search harbour limit --json
[Bash]  mesa vault read "org:wiki/harbour-limit.md" --json
TIDE HIGH 4.2 m, limit 4.1 m, source org:wiki/harbour-limit.md
```

The 4.1 m limit and the 0.3 m to add are only in the company's note, and the form of the answer only in the company's Skill.

### A Skill, improved by a second person

Bo changes one line. This is all that leaves the Mac, with the reason and Bo's name:

```console
$ git diff --cached                           # on Bo's Mac
-3. Answer with one line and nothing else: `TIDE <SAFE|HIGH> <corrected height> m, limit <limit> m, source <note path>`.
+3. Answer with one line and nothing else: `TIDE <SAFE|HIGH> <corrected height> m, limit <limit> m, margin <limit minus corrected> m, source <note path>`.
$ git commit -m "Tide check: say the margin too" && git push origin bo-margin

$ git merge --squash origin/bo-margin         # Ada's Approve: one commit by Bo, signed by Ada
$ git commit --author="Bo <bo@lantern.example>" -m "Tide check: say the margin too"
$ git tag -s approved-3 -m "Tide check: say the margin too" && git push origin main approved-3

$ take.sh ada
  approved-3: Tide check: say the margin too (Bo), approved by ada@lantern.example
```

The same question in Ada's next session, with nothing else done on that Mac:

```console
TIDE HIGH 4.2 m, limit 4.1 m, margin -0.1 m, source org:wiki/harbour-limit.md
```

Cy then took it back the same way (`approved-5`), and the next session answered in the old form again.

### A bot, shared, installed and improved

```console
$ $M bots export tide-watch --out tide-watch.json --lessons "Spring tides come in pairs: check the day after too" --yes   # Ada
$ take.sh bo                                  # after Cy approved it
  approved-2: Share the bot tide-watch (Ada), approved by cy@lantern.example
$ $M bots import org/current/bots/tide-watch.json --project tide-tables --yes --json     # Bo, cut
"permissionMode":"ask", "skills":["tide-check"], "memory":["2026-12-21: Spring tides come in pairs: check the day after too"],
"rules":[{"name":"morning-tides","enabled":false,"cron":"0 7 * * *","guardrail":"ask", ...}], "skipped":[]
```

What Ada's bot remembered about Ada ("Ada prefers to hear it before coffee") is not in the file. On main, without the prototype's second Skills folder, the import skips the Skill: `no skill tide-check in Mesa's library`.

Bo makes the rule look two days ahead, adds a lesson, and proposes both; Ada approves (`approved-4`). Ada had moved the rule to 5:30 meanwhile. A 25-line script did the field-by-field comparison on Ada's Mac:

```console
$ merge.py org/2/bots/tide-watch.json mine.json org/4/bots/tide-watch.json
by itself        lessons: ["Spring tides come in pairs: check the day after too", "A north wind adds up to 0.2 m at Lantern Bar"]
by itself        rule morning-tides: prompt: "Check the tides of tomorrow and the day after with the tide-check Skill and list those that are HIGH, the smallest margin first."
yours, kept      rule morning-tides: when: {"when": "cron", "cron": "30 5 * * *"}
```

Applied with `mesa automations edit` and `mesa bots remember`, `mesa bots show` had the new words, Ada's 5:30, Ada's own memory and Bo's lesson. No rule fired in the run, as no scheduler was installed.

### Trying to get round the approval

Each was pushed to the host, which here had no rules of its own, so only the Mac's checks stood in the way. Each time the Mac stayed on `approved-7`:

| Tried as `approved-8` | `take.sh bo` |
| --- | --- |
| A push to main, no mark | `this Mac uses approved-7` |
| Eve signs the mark, or nobody does | `not signed by an approver` |
| Eve adds Eve to `approvers` and signs | `not signed by an approver` |
| Ada approves Ada's own change, or one that lies under Bo's | `ada@lantern.example approved their own change` |
| Ada signs a change with Bo's name forged on it, not in main | `it did not go through the company's repository` |
| An old approval under a new number | `the signature is for another version` |
| A Skill with `"allowed-tools": Bash(*)`, or a command in either form | `a Skill would run something by itself` |
| A `.claude-plugin`, or a `.gitattributes` that turns harmless text into a command as it unpacks | `it holds a hidden file` |
| A note that is a link to `/etc/hosts` | `it holds a link or a submodule` |

An old mark moved to another commit was refused by the fetch, and a Mac given another first version took nothing. The `.gitattributes` one got through the first form of the script, which looked at the files as committed: that is why check 7 looks at them as unpacked. An OpenPGP signature was not tried, as `gpg` is not on this Mac; the script turns it off.

A mistake is mended going forward: Ada approved a Skill with a command in it, and then Bo's change that takes it out.

```console
  approved-8 refused: a Skill would run something by itself
  approved-9: Take the command out (Bo), approved by ada@lantern.example
  this Mac uses approved-9
```

Before that, the right way in: Ada approved Bo's proposal to become an approver (`approved-6`), and Bo approved a note of Ada's (`approved-7`). A Mac that joined after all this went through all seven versions. With the host gone, a Mac stayed on what it had. A look with nothing new took 0.05 s against the local host.

### The default way on real GitHub

Walked on 2026-12-22 for #1526 with two accounts and two throwaway Macs, in the app where it has a screen: start, invite, propose, approve, merge, arrive.

| Step | What GitHub did |
|---|---|
| Start in a free private repository | Made, and joined by a second Mac. The approval rule is refused with a 403, and Mesa says so until there is one. |
| Merge without an approval, the rule on (public for that moment) | Refused, for the administrator too. The author cannot approve their own. |
| Approve as the second person, then merge | Arrives on both Macs. The one that looked in the second after the merge was told of no pull request for it, so a Mac now asks again for an hour. |
| Force push of the main branch to an older version | Both the version in use and its Skills stay; Mesa and `mesa doctor` say why. |
| Merge a Skill with `allowed-tools` | Refused on the Mac; the last good version stays. |

Git gives what one credential helper answered to every other one to keep, so beside macOS's own helper gh's token was put into the person's keychain. Mesa's git at the library now has gh's helper alone, and the person's own sign-in only where gh has none.

Not proven: Mesa itself making the rule where the plan has it, an organisation, a paid plan, and a person who may only read.

### On a real GitHub repository

Tried on 2026-12-21 for #1526 on a public repository with two accounts, an administrator and one with write access, with the rules of lock one on and nobody on the bypass list. **Private repositories on a paid plan are not proven**, nor the rights of an organisation: on a free plan GitHub answers 403 for the rules of a private repository, which is also how Mesa can tell.

| Tried | GitHub |
| --- | --- |
| Push to main, force push, or a move of main through the API, by the administrator or the other | Refused |
| Approve one's own pull request | Refused |
| Merge without an approval, with `--admin` or through the API too | Refused |
| Push once more after the approval | The approval was dropped, and the merge refused until a new one |
| Create an `approved-*` tag without being named for it; move or delete one, for anyone | Refused |
| Switch a rule off, by the account with write access | Refused |
| Push, by an account whose access was removed | Refused |
| Switch a rule off, by the administrator | **Works, with one call.** Each Mac's signature check is what is left then. |
| Merge a commit with a forged author name | **Works**, and the name stays. The author is a claim. |
| Merge a change to a folder whose only code owner wrote it, with the approval of someone who does not own it | **Works.** So an approver's part is enforced by each Mac. |

- A rebase merge keeps each commit's author. The committer becomes the merging account, with the name and email of its profile: a personal address would be seen by everyone who can open the library.
- On a personal account's repository others can only be given write access. Admin, maintain and read exist only in an organisation.
- Right after a merge the API did not yet say which pull request a commit came from.

## A key behind Touch ID

Tried on 2026-12-21 for #1526 on one Mac with Touch ID, with a person there, a made-up library and a key that was deleted after.

| Tried | Result |
| --- | --- |
| Make a key in the Secure Enclave that asks for a finger (`sc_auth create-ctk-identity -k p-256-ne -t bio`) and take its handle for SSH (`ssh-keygen -K` with `/usr/lib/ssh-keychain.dylib`) | Works, with what macOS brings. The handle is an `sk-ecdsa-sha2-nistp256@openssh.com` key. |
| Sign the mark of a version with it | A Touch ID prompt came up, the person touched the sensor, and the signature says that a person was there. |
| Join and take that version with Mesa | Mesa took it, with the key's owner as its approver. |

Not tried: a Mac without Touch ID, and whether the prompt also takes the Mac's password. An agent could not type that, but a person who knows it could.

## Not proven

| Unproven | What shows it | If it is not so |
| --- | --- | --- |
| The same rules hold in a private repository on a paid plan, and in an organisation | A private test repository there. The owner's to allow. | Mesa's check before it starts a library refuses there |
| A Mac without Touch ID can hold such a key | The same trial there, or with a security key | That person needs a security key to propose or approve |
| Codex and Antigravity use a company Skill | The same question in each | They read the same links as today's Skills, so little is expected |
| A session that is already running takes a changed Skill when it loads it next | A long session across an update | The notice says "from your next session" |
| The company notes in the app: `mesa vault read` still gave an `obsidian://` address that names the wrong vault | Seen in the run | An `org:` note has no such address |

## Draft: the CONTEXT.md entries

> ## Company library
>
> The Skills, bots and notes a company shares, in a private git repository it owns. A profile is joined to at most one, by the managed config (`library.url`, `library.start`, `library.profiles`) or by an invitation, and a profile that is not joined sees nothing of it. Its approved Skills are on in every project of the profile and arrive by themselves; its bots are a list to install from; its notes are the Org vault. Each approved version is a read-only folder in the profile, and Mesa never writes into one.
> Not: Mesa's library (the Skills Mesa ships), a registry, a marketplace, the managed config (rules).

> ## Org vault
>
> The notes of the Company library, read beside the profile's own Vault and never written. Its paths start with `org:` in `mesa vault search`, `read` and `context`, and the Vault scope holds within it. Between equal search results the person's own comes first.
> Not: Vault (the one the profile owns and Mesa writes to).

> ## Proposal
>
> A change to the Company library that a person sends from Mesa: the exact difference, a reason and their name. A session or a bot may draft one, and only a person sends it.
> Not: Bot proposal (a bot asking its person), pull request (what it becomes at the git host).

> ## Approval
>
> A second person's yes to a Proposal, given in Mesa by one of the library's approvers and never by its author. The repository enforces it, the approver's key signs the version, and each Mac checks both before it uses the version. Taking a change back is a Proposal and needs one too.
> Not: project trust (one person, for one project's scripts), Guardrail, PR review.

"Exactly one vault per profile" in Profile becomes "Exactly one vault a profile owns and Mesa writes to; a joined Company library adds a read-only one".

## Draft: the ADR

> # ADR: A company library is a signed git repository that a profile reads and never writes
>
> Status: proposed. Date: 2026-12-21. Evidence: docs/spikes/org-repo.md. Amends "exactly one vault per profile" (`CONTEXT.md`) and the scope of ADR-0011, as ADR-0031 left it.
>
> ## Context
>
> A company wants its people to share Skills, bots and notes and to improve them for each other, with no Mesa server (#1378). Approved changes run on every Mac with nobody pressing anything, so the approval must hold without trusting the app that shows it.
>
> ## Decision
>
> - The library is a private git repository the company owns. Rules are not in it: they are in the managed config and hold in every profile.
> - A Mac is given the address and the first version's commit id, by the managed config or an invitation. Everything after is checked from there.
> - A version is used only when it follows the last good one, is in the repository's main branch, and is signed by an approver whom the last good one names and who wrote none of it. The host enforces a second person on its side, and a library is not started where it cannot.
> - A library version may hold no Skill that grants itself tools, runs a command as it loads, or brings hooks, a plugin or a server.
> - Skills arrive by themselves. Bots are installed by a person, start switched off, and wait for a yes to anything that makes them run, reach or cost more.
> - A profile still owns one vault, the only one Mesa writes to. A joined library adds a read-only one under `org:`. Work and personal stay two profiles.
> - A session or a bot may draft a proposal; a person sends it, and another person approves it.
> - Nobody's use is counted for the company.
>
> ## Consequences
>
> - A stolen push right, or a stolen approval key, changes nothing while the host's rules are on. An approver's key together with accounts at the host changes everything.
> - Everyone needs an account at the git host, and the company a plan whose private repositories have rules.
> - Two approvers at least: with one, that person's own changes cannot be approved.
> - A Skill is instructions. An approved bad one reaches every Mac within minutes, and taking it back takes as long.

## The owner's choices

| Choice | Recommended | The other way |
| --- | --- | --- |
| What to build first | Skills with propose and approve (0.98 by the Decision model) | The bot list first: quicker, and its bots would lack their Skills |
| How many approve | One, not the author | Two: safer, slower, and a small company gets stuck |
| Does an approval need a touch | Yes | A key in a file: simpler, and an agent on the approver's Mac could approve |
| Do an installed bot's words change by themselves | Yes, when the person had not changed them; anything that widens it waits | Always ask: quieter for the careful, and most bots stay old |
| Where the host has no rules (a free GitHub plan) | No library | Start one with a warning: an approver could then approve their own change under another name |
| Is use counted | No | A count of each Skill, without names, that each person agrees to send: later, if a company asks |
| Taking back | The same way, a second person | One approver alone: quicker in an emergency, and an exception to both locks |
| Which git host | GitHub first | Bitbucket as well: about one more issue for each part that proposes or approves |
| Guardrail patterns and Automations | Left out | Patterns as a managed key later, not in the repository |

## Proposed issues, in order

Half a day at most each; S is under 2 agent hours, M under 4. None is created. Each has its command with `--json` and its screen, as every capability does. The screens wait for the look the owner picks (#1379), and #1381 adds the three `library.*` keys.

| | Issue | Size |
| --- | --- | --- |
| 1 | library: spike, one approval on a real private GitHub repository with its rules, and a key that needs a touch | S |
| 2 | library: join by the managed config or an invitation, and leave (`mesa library join, status, leave`) | M |
| 3 | library: take approved versions by themselves, with the seven checks and a `doctor` row | M |
| 4 | skills: company Skills in every project of a joined profile, with what is new in the Inbox and a switch for each | M |
| 5 | library: change a company Skill, try it, and propose it; drafts from a session wait for a person | M |
| 6 | library: approve, send back and take back in Mesa, with the approval key | M |
| 7 | library: start one from Mesa, with its repository, its rules and its approvers | M |
| 8 | bots: the company's bots as a list to install from, the suggested first | S |
| 9 | bots: an installed bot takes improvements field by field, and a person proposes one with the lessons they pick | M |
| 10 | vault: read the Org vault in search, read and context, and propose a note | M |

Skills work end to end after 7, and bots after 9. Issue 7 comes late on purpose: until then a repository made by hand is enough to build and test on. Issues 3 and 6 also need `/security-review`. The guide (#1524) follows 7.
