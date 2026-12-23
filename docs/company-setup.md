# Setting Mesa up for a company

For whoever looks after Mesa at a company. The guide in **Settings > Organization > Set up Mesa for a company** asks a few questions and makes one file for your device management. All of it is optional: pick only the parts you want, stop when you like, and come back later. No setting on your own Mac changes; a library you make or join in the guide is there at once.

What the people in your company see is in [company-people.md](company-people.md).

**Try it on one Mac first.** Nobody has uploaded this file to a real device management product yet. The other things nobody has tried for real are [below](#not-tried-for-real).

## The steps

| Step | What you choose | Good to know |
| --- | --- | --- |
| Rules for agents | Which agents people can start, whether agents ask before they act, stricter checks on risky commands, and what else people may use | It holds for what is started in Mesa. An agent started in a plain terminal follows its own settings, [below](#the-agents-own-settings) |
| Sharing | Only your people can open a shared session, your own storage too, or no sharing | The first costs nothing, and people do nothing for it. For your own storage your provider may charge, and each person adds a key once |
| Sign-in | Which work accounts people have | You sign in once to try it, and Mesa keeps nothing of that. More in [company-sign-in.md](company-sign-in.md) |
| Activity record | Where the record goes, and which work is in it | More in [audit-log.md](audit-log.md) |
| Shared skills and bots | A new library, or the one you have | The only part that also works without device management: you send people an invitation |

The last step, **Give it to your Macs**, has four parts:

1. **See it first.** The preview shows what your people will see. It turns nothing on.
2. **Save the file.** Pick your device management, then save. If a part was not tested, this step says so.
3. **Upload it** with the steps of your product, [below](#where-to-upload-it). Try it on one Mac first.
4. **Give your people access to the library**, if you share skills. Its repository is at GitHub or Bitbucket, and you add them there: reading is enough to get the skills.

With shared skills alone there is no file. The last step is then **Invite your people**: give them access, and send them the invitation.

Only whoever runs your device management can change the rules, the sign-in, the sharing and the record on a Mac.

Two choices in the activity record deserve a second look:

- **A shared folder.** Whoever can open the folder can read, change or delete the record, so give access to the right people only. A change shows when you check the record (`mesa audit verify`); it is not stopped.
- **Which work.** The guide starts with a profile called `work`, so nothing personal is sent. Everything in people's first profile also sends what they did there before the file came, personal work included.

**Who may change a shared skill** is decided at the repository, not in Mesa. Without a rule there, anyone who can write to it changes a skill on every Mac, so ask for a second person's approval; on the free GitHub plan a private repository cannot. The strictest way is a library with signed approvals (`mesa library start --signed`), where an owner, admins, approvers and members each have their own rights ([ADR-0042](adr/0042-company-library-signed-git-repository.md)). The shared skills arrive in the profile the record is about, or in people's first one when there is no record.

## The file

Mesa saves `Mesa for <company>.mobileconfig` in Downloads, readable by you alone, after it read the file back with the code that reads it on each Mac.

- With company-only sharing it holds **the key that opens your company's shares**, and with your own Google client that client's secret. Every Mac that gets the file can read them. Delete your copy after you upload it.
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
mesa company set rules < rules.json      # answers by their managed key; {} takes the defaults
mesa company check library               # tries it for real
mesa company preview                     # what your people will see
mesa company file --for jamf
```

`mesa company set` reads the answers from standard input, so a secret is not in the terminal's history. The setup itself is in `~/.mesa/<profile>/company/`, with no secret in it. Mesa never reads it as rules: only the file that device management delivers counts. An agent session can look at the setup and cannot change it.

Every key the guide leaves out can still be written by hand; the list is in [spikes/managed-config.md](spikes/managed-config.md#the-keys).

## Not tried for real

These were built from the vendors' documents and tested against fakes:

- every device management product, and a file that one delivered to a managed Mac
- sign-in with Microsoft, Okta and any other provider but Google
- a library at Bitbucket
- the activity record to Splunk, Datadog, a bucket or another address

Mesa also does not stop a person who has admin rights on their Mac.
