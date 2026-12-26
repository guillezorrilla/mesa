# Setting Mesa up for a company

For whoever looks after Mesa at a company. The guide in **Settings > Organization > Set up Mesa for a company** asks a few questions and makes one file for your device management. All of it is optional: pick only the parts you want, stop when you like, and come back later. No setting on your own Mac changes; a library you make or join in the guide is there at once.

What the people in your company see is in [company-people.md](company-people.md).

**Try it on one Mac first.** Nobody has uploaded this file to a real device management product yet. The other things nobody has tried for real are [below](#not-tried-for-real).

## The steps

One question at a time, beside a list of every step. The shared skills, the work sign-in and the record can wait: press **Not now**, and set them up on any later day from the same list.

| Step | What you choose | Good to know |
| --- | --- | --- |
| Your company | Its name | Your people read it in Mesa |
| Rules for agents | Which agents people can start, whether agents ask before they act, stricter checks on risky commands, and what else people may use | It holds for what is started in Mesa. An agent started in a plain terminal follows its own settings, [below](#the-agents-own-settings) |
| Shared skills and bots | A new private repository, or the skills you have already | [Below](#shared-skills) |
| Shared sessions | Who can open a session someone shares: only your people, anyone with the link, or nobody | Only your people costs nothing, and they do nothing for it. To keep shares in your own storage, use the terminal: your provider may charge for it, and each person adds a key once |
| Work sign-in | Which work accounts people have, with every ending of your company's emails | You sign in once to try it, and Mesa keeps nothing of that. If the provider says your account belongs to another domain, the guide offers to add it. More in [company-sign-in.md](company-sign-in.md) |
| Record of the work | A folder you share, or a tool you have | More in [audit-log.md](audit-log.md) |
| Server | Mesa's server, or one of your own with its address | Mesa's costs nothing. Your own runs in your Cloudflare account, which Cloudflare bills to you: [broker.md](broker.md#a-broker-of-your-own). Mesa asks the address before it is kept, and says which parts are set up. Phone notifications do not arrive with it, and a Mac that used Mesa before unpairs and pairs its phone, and connects its ticket tools again |
| Look it over | Nothing: you read what your people will read, and see what you left out | It turns nothing on. After a change you look again |
| Turn it on for your Macs | Which app manages your Macs | Save the file, and send it with the message Mesa wrote to whoever looks after that app |
| Invite your people | Who gets the shared skills | Send them the message with one link |

With shared skills alone, or with sharing left open to anyone, there is no file, and that step says so.

Only whoever runs your device management can change the rules, the sign-in, the sharing and the record on a Mac.

**A shared folder for the record.** Whoever can open the folder can read, change or delete the record, so give access to the right people only. A change shows when you check the record (`mesa audit verify`); it is not stopped. The guide collects a profile called `work`, so nothing personal is sent. Collecting people's first profile is possible in a terminal, and also sends what they did there before the file came, personal work included.

## Shared skills

**You have skills in a repository.** Mesa looks at it first and changes nothing. It says which skills are ready to share and which need a change, and why. Then you choose:

- **Where they are now.** Mesa opens a pull request that adds one small file, `library.yaml`. A skill that may not be shared is named in it and left out, and your team keeps using it as before. Nobody gets the skills until your team merges it. This works for a private repository whose main branch is `main` and whose skills are in `skills/`.
- **In a new private repository.** Mesa copies the skills that are ready. The old repository stays as it is. Skills in `.claude/skills` can only be copied. Pick this too when the repository holds code that not everyone may see: whoever gets the library can read its whole repository.

**Who may change a shared skill** is decided at the repository, not in Mesa. Without a rule there, anyone who can write to it changes a skill on every Mac, so ask for a second person's approval; on the free GitHub plan a private repository cannot. The strictest way is a library with signed approvals (`mesa library start --signed`), where an owner, admins, approvers and members each have their own rights ([ADR-0042](adr/0042-company-library-signed-git-repository.md)). The shared skills arrive in the profile the record is about, or in people's first one when there is no record.

**Letting people in.** On GitHub you add them in the guide, by name, team or work email. For an email Mesa first says what it means: GitHub sends an invitation to your organization, which can use a paid seat and which only an owner of the organization can send. Nothing is sent before you press. If new people in your organization can open no repository by themselves, Mesa says so instead: invite them on GitHub, then add them by name. A personal GitHub account has no right that only lets people use the skills: everyone you invite can also change them, so Mesa says it and asks before it invites. For the smaller right the library has to belong to an organization. Whoever was invited has to accept at GitHub before they can join. On Bitbucket you add people on its own page, which the guide opens.

**What Bitbucket needs.** Before you start a library there, look at a repository there or move one there, have these on your Mac. So does everyone who proposes a change from Mesa, and a Mac without them does not say who approved a version. Getting the shared skills needs only a sign-in that git has for Bitbucket.

- `twg`, Atlassian's own tool: `brew install atlassian/twg/twg`.
- An Atlassian account with a Jira or Confluence site, signed in with `twg login`. An account that has Bitbucket alone cannot sign in to `twg`, so a company that uses only Bitbucket cannot have its library there.
- A Bitbucket token, which `twg` needs beside the sign-in: `twg setup bitbucket`.

**Email addresses in the history.** When GitHub merges a pull request with a squash, it writes the email address each person chose at GitHub into the library's history, for good, where everyone in the library can read it. Each person can keep theirs private at GitHub, in Settings > Emails, with **Keep my email addresses private**. Bitbucket does the same with a merge commit and with a squash: the one it made held the person's email address. A fast forward did not, as it makes no commit of its own.

**Moving from GitHub to Bitbucket, or back.** Mesa copies the main branch with its history to a new private repository, and the old one stays until you delete it. Other branches, pull requests and Git LFS files are not copied. After it:

1. Let your people into the new repository.
2. Send the new file for your Macs, and they change over by themselves. Without device management, send the new invitation: each person reads the old and the new place and agrees once.
3. Delete the old repository when everyone changed over.

A library with signed approvals cannot move, as Bitbucket has no rules for them.

## The file

Mesa saves `Mesa for <company>.mobileconfig` in Downloads, readable by you alone, after it read the file back with the code that reads it on each Mac.

- With company-only sharing this file holds **the password to everything your people share**: the key that opens your company's shares. With your own Google client it also holds the password Mesa uses for your Google sign-in. Whoever has the file can read them, and so can every Mac that gets it. Send it privately, only to the person who looks after your Macs, and delete your copy after it is uploaded.
- The key is made once and stays in your login Keychain, so a new file opens the old shares too. On another Mac, or after a lost Keychain, put it back with `mesa company key`; it is `sharing.companyKeys` in the file you uploaded. Mesa does not make a new one by itself, as older shares would stop opening.
- After a change, save the file again and replace the old one in your device management. It has the same identifier.
- A team can have a file of its own, with the same key: `mesa company team design`. Give each Mac one of the files, not both.

## Where to upload it

Choose the channel or level for the **device**, not for the user. These steps were read in each product's own guide on 2026-12-22 and not tried.

| Product | Where | Its guide |
| --- | --- | --- |
| Jamf Pro | Computers, Configuration Profiles, Upload. Keep the level at Computer Level | [Uploading a configuration profile](https://learn.jamf.com/r/en-US/jamf-pro-documentation-current/Uploading_a_Configuration_Profile_macOS) |
| Microsoft Intune | Devices, Configuration, Create, New policy, macOS, Templates, Custom. Deployment channel: Device, which cannot be changed later | [Custom settings](https://learn.microsoft.com/en-us/intune/device-configuration/templates/configure-custom-settings-apple?pivots=macos) |
| Iru (Kandji) | Library, Add Library Item, Custom Profile | [Custom profiles](https://docs.iru.com/en/endpoint/library/library-items-profiles/custom-profiles-overview) |
| Fleet | Controls, OS settings, Configuration profiles, Add profile | [Custom OS settings](https://fleetdm.com/guides/custom-os-settings) |
| JumpCloud | Device Management, Policy Management, Add New, macOS, MDM Custom Configuration Profile | [Custom profile policy](https://jumpcloud.com/support/create-mac-or-ios-mdm-custom-configuration-profile-policy) |
| Another product | Where it takes a custom configuration profile for macOS | |

**Who did it.** With the sign-in, the activity record names the person who signed in. Without it, the file asks the product to fill in the person's address, which Jamf, Intune, Iru and Fleet (Premium) say they do. JumpCloud and others do not, so the record then names the Mac only.

To see whether it arrived, open Settings > Organization on that Mac, or run `mesa doctor`.

## The agents' own settings

Mesa's rules hold for what Mesa starts. To limit an agent wherever it runs, also set its own company settings: [Claude Code](https://code.claude.com/docs/en/settings), [Codex](https://developers.openai.com/codex/enterprise/managed-configuration).

## In a terminal

The guide and the commands work on the same setup.

```sh
mesa company parts rules library --name "Lantern Cove"
mesa library look lantern-cove/agent-skills   # changes nothing
mesa library adopt lantern-cove/agent-skills  # opens the pull request; --merged after it
mesa company set rules < rules.json      # answers by their managed key; {} takes the defaults
mesa company check library               # tries it for real
mesa company later sign-in               # not now
mesa company check server --json         # what your own server has set up
mesa company preview                     # what your people will see
mesa company checked                     # you looked it over
mesa company file --for jamf
mesa company message macs --for jamf     # what to send with it
mesa library give-access maya-tides      # an email needs --yes
mesa company message people
```

`mesa company set` reads the answers from standard input, so a secret is not in the terminal's history. The setup itself is in `~/.mesa/<profile>/company/`, with no secret in it. Mesa never reads it as rules: only the file that device management delivers counts. An agent session can look at the setup and cannot change it.

Every key the guide leaves out can still be written by hand; the list is in [spikes/managed-config.md](spikes/managed-config.md#the-keys).

## Not tried for real

These were built from the vendors' documents and tested against fakes:

- every device management product, and a file that one delivered to a managed Mac
- sign-in with Microsoft, Okta and any other provider but Google
- at Bitbucket: two people, so an approval by a colleague, rules for a branch, and what Mesa says when somebody's access ended; and moving a library there or back
- adding people, teams and emails of an organization to a library from Mesa
- a server of your own at Cloudflare, set up from `wrangler.company.toml`
- the activity record to Splunk, Datadog, a bucket or another address

A library at Bitbucket was tried on 2026-12-23 with one account: a private repository with skills became the library, was joined, changed by a merge commit, a squash and a fast forward, and left.

Mesa also does not stop a person who has admin rights on their Mac.
