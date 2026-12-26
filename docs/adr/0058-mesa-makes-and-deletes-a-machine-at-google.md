# ADR-0058: Mesa makes a machine at Google itself, and deletes only what it made

Status: accepted, amends ADR-0048 (Mesa made nothing at a cloud) and ADR-0055 (a machine behind a gateway, whose key is trusted, and the yes to the install). Amended by ADR-0060: Amazon and Microsoft too.
Date: 2026-12-24

## Context

A guide told a person how to make a machine at Google: about twenty steps in three places, with commands to paste. A step left out could leave SSH open to the internet, or a disk that goes on costing. #1660 asks for three steps in the app. What is made costs money, so a mistake here is a bill.

## Decision

- **Google's own `gcloud` does it**, with a folder of Mesa's own for its sign-in and settings, `~/.mesa/.google`, which only the user can read. Each run drops the person's `CLOUDSDK_*` settings and `GOOGLE_APPLICATION_CREDENTIALS`, names its account and project, and asks nothing. The person's other sign-ins are neither read nor changed. Mesa has no client of its own at Google and no server between.
- **Nothing is made before the person's Create.** Until then Mesa only reads: the sign-in, the billing accounts, the projects. No active billing account is said before anything is asked. Mesa shows no price, as prices change, and says that it costs until it is deleted.
- **Only a person creates, deletes or forgets one.** The commands are refused inside a Mesa session, also with `--yes`.
- **It is written down first.** The machine's entry in `~/.mesa/.machines.json` has the account, the project, the place and a random mark before Google is asked for anything, and the part that comes next. Each part looks for what is there before it makes something, so a run that was cut off is gone on with by the same command, or deleted.
- **Each machine has a network of its own**, with one rule: SSH from Google's gateway (Identity-Aware Proxy), `35.235.240.0/20`. So the networks, rules and machines of a project the person had are not touched. Mesa then reads the rules in effect. When one of an organization lets others reach SSH, it names it and asks. The machine has an address, as it must reach the internet, which goes with it. No address is reserved and there is no Cloud NAT, as both cost by themselves.
- **In a project the person had** Mesa turns on two services, Compute Engine and Identity-Aware Proxy, which the page names before Create. It never changes who has access: when the account may not use the gateway, it says which role is missing.
- **Programs on the machine get no access to the account at Google**: no service account and no scopes. Keys of the project do not open it.
- **SSH goes through the gateway alone**, by the one option that ADR-0055 left room for in `machines/ssh.rs`. The key the machine answers with is read from Google (guest attributes), so nothing is trusted on first sight. When Google does not say it in time, the person is asked about the fingerprint, as for any machine.
- **Create is also the yes to install Mesa** there, and the page says so. The user Google makes needs no password for `sudo`, so no terminal is shown.
- **Deleting takes only what bears the mark.** The machine must have both the id Google gave and the mark. Then go its disk, its rule and its network. Mesa reads the lists again: it says "gone" only when they have neither the machine nor the disk, and no reserved address is left of it. Otherwise it says that it may still cost money, links to Google's page and keeps the entry, so it can look again. The sign-in is taken back when the last machine of that account is read as gone or is forgotten, and every one when no machine is left. It stays when the person signs in, or takes a machine back to choose another, and then creates none: the next delete takes it back.
- **An empty project stays**, since a deleted one counts against the account's limit for 30 days. It costs nothing, and the next machine uses it. Mesa knows its own projects by a list on this Mac, `~/.mesa/.google-projects.json`, not by anything at Google: somebody else can share a project that looks like one of Mesa's, and would then hold the machine and spend from the person's billing account.

## Considered

- **Google's API without `gcloud`**: it needs a client of Mesa's at Google with access to a person's whole cloud, which Google reviews, and a gateway protocol to write.
- **The person's own `gcloud` sign-in**: Mesa would act with whatever account and project were chosen last.
- **The default network with its open rules deleted**: in a project the person had, those rules are theirs.
- **Deleting the whole project**: right for one Mesa made, wrong for one they had, and two ways to delete are one too many.
- **A machine without an address**: it needs Cloud NAT to install anything.

## Consequences

- `logs.cloud` in a company's Managed config is about reading its logs, and does not turn this off. As with every machine, the company's rules do not apply there, and the page says so.
- The sign-in is a file of `gcloud`, which any program that runs as the user can read, as with `gcloud` itself.
- Whoever administers a shared project can get into the machine. A project only for it is the first choice.
- Google does not document the texts of most refusals. Mesa knows several by their words and shows the others as they came.
- Someone who forgets a machine without deleting it pays on. Mesa says so, and then only Google's page deletes it.

## Evidence

`rust/mesa-cli/tests/app_machine_google.rs`, with a stand-in for `gcloud` that keeps what is made and every call: what runs before Create, each refusal, a cut at each command, a project with other things in it, a rule of an organization, a key Google does not say, deletion, and a deletion that cannot be read.

**Not run at Google yet.** From Google's docs of 2026-12-24, and not all of it is in them: the form of the guest attributes, the texts of refusals, and whether the billing commands need a service turned on first.

## Amended 2026-12-24: what the cloud does now, and a window that was closed (#1687)

While Mesa has a cloud make or delete something, `mesa machines list --json` says it in the machine's `cloud.now`. The line is in a file with the number of the process that waits, `~/.mesa/.machine-now/<name>`, so one that ended says nothing. Making a machine goes on after its window was closed, part by part, and a second call for the same machine waits up to 20 minutes for the first to end before it looks. Each part still looks for what is there before it makes something.
