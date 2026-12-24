<p align="center">
  <img src="docs/assets/mesa-mark.png" width="112" height="112" alt="The Mesa mark">
</p>

<h1 align="center">Every agent remembers your project.</h1>

<p align="center">
  <strong>Mesa</strong> is the Mac app above Claude Code, Codex and Gemini.<br>
  One shared memory across every project, your tickets and pull requests in one place, and proof of what it changed.<br>
  Bots that keep working toward your goals, and an iPhone app to answer and steer every session away from your desk.
</p>

<p align="center">
  <a href="https://github.com/guillezorrilla/mesa/releases/latest/download/Mesa_universal.dmg"><strong>Download for macOS</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="https://forms.gle/NT6UXQe61MiSM7P26">iPhone beta</a>
  &nbsp;&middot;&nbsp;
  <a href="https://mesaai.dev">Website</a>
  &nbsp;&middot;&nbsp;
  <a href="#quick-start">Quick start</a>
</p>

<p align="center">
  <a href="https://github.com/guillezorrilla/mesa/actions/workflows/ci.yml"><img src="https://github.com/guillezorrilla/mesa/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/guillezorrilla/mesa/releases/latest"><img src="https://img.shields.io/github/v/release/guillezorrilla/mesa?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-lightgrey?logo=apple" alt="macOS 14 or later">
</p>

<p align="center">
  <img src="site/img/02-diff.webp" alt="A Claude Code session reads the team's decision from the vault before writing code, with the Diff panel showing everything it changed since main">
</p>

## Why Mesa

Running agents side by side is solved: every agent manager gives you a board of terminals, and Claude Code and Codex now ship one of their own. Mesa works on what they leave out: **what each agent knows when it starts, and whether that help actually works.**

> In paired tests, Claude Code solved **12 of 12** tasks with Mesa and **0 of 12** without it. Codex went from **3 to 10 of 12**, in about a fifth of the time per solved task. ([evaluation](docs/spikes/decision-assistance-evaluation.md))

- **One memory, every agent.** Decisions, notes and session summaries land in one Obsidian vault of plain Markdown on your Mac. The next session reads it, in any project, with any agent. Import context from Jira, Confluence, Notion, Linear, ClickUp and GitHub.
- **Proof, not promises.** A feature that claims to make agents better ships only if it beats plain Claude Code or Codex in a paired test. **Impact** shows what Mesa decided and kept for you, and what happened next; mark any moment **Not right**.
- **Your whole workday.** Tickets from Jira, Linear, ClickUp and GitHub Issues, PR reviews on GitHub and Bitbucket, and a diff for every session, next to the agents doing the work.
- **Bots that stay on the job.** Give one a goal and it keeps working toward it, on its own schedule, and brings you only what needs you.
- **Use every agent, depend on none.** Claude Code, Codex and Gemini (through Antigravity CLI) run unchanged with your own subscriptions. No Mesa account and no API key.

## Bots

A bot is a named agent that stays: one chat you always come back to, a memory in your vault, and its own workers.

<p align="center">
  <img src="site/img/09-bots.webp" alt="The bot Scout: its chat explains why main was red, and its panel shows one decision that needs you, the work in progress, planned and closed, and what it spent this week">
</p>

- **Goals it measures.** Give a bot a standing goal with milestones. A Heartbeat or a daily, weekly or monthly check-in wakes it to work toward them.
- **Asked from anywhere.** Mention it in Slack, label a ticket `bot:<name>`, or start a comment with `@mesa <name>` on a ticket or a pull request (GitHub, Bitbucket, Jira, Linear, ClickUp). It works on your Mac and answers there, and you choose who else may ask.
- **An Advisor before you.** An Advisor bot answers your sessions' questions and checks their plans and pull requests first. What only you can decide waits for you.
- **You stay in charge.** A bot proposes changes to its own setup, and you apply, decline or undo them. A read-only bot answers and changes nothing. See what each one costs, set a weekly budget, and pause it at any time.
- **Ready to start.** Pick a template (CI failures, Pull request review, Ticket triage and more), or let Mesa suggest bots from the work you repeat. Share one as a file.

## Mesa for iPhone

Your Mac keeps doing the work; your phone keeps you in it. Mesa for iPhone is in **private beta on TestFlight**: [request access](https://forms.gle/NT6UXQe61MiSM7P26) with your email and you get an invite, then pair it from **Settings > Phone** on your Mac (or `mesa phone pair`) by scanning the QR code.

<table>
  <tr>
    <td align="center" width="33%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/phone-agents-dark.webp"><img src="site/img/phone-agents-light.webp" width="240" alt="The Agents tab: one session needs you, two are working and three are done, across three projects"></picture></td>
    <td align="center" width="33%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/phone-prompt-dark.webp"><img src="site/img/phone-prompt-light.webp" width="240" alt="A session asking permission to run pnpm test export, with Allow and Deny on the phone"></picture></td>
    <td align="center" width="33%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/img/phone-chat-dark.webp"><img src="site/img/phone-chat-light.webp" width="240" alt="A session chat on the phone: the agent explains what it found, edits a file, and a live line says it is running the tests"></picture></td>
  </tr>
  <tr>
    <td align="center">Every session</td>
    <td align="center">Allow or deny</td>
    <td align="center">Watch it work</td>
  </tr>
</table>

- **Pinged when it matters.** A notification when a session asks a question, needs permission or finishes while you are away, and badges for what needs you.
- **Every session, live.** Needs you, Working and Done across your projects and Macs. A session's chat shows the agent's commands, reads and edits as they happen, and its terminal in its own colours.
- **Reply and answer.** Answer a prompt with the same options as at your desk, or send the next step with a saved prompt or a screenshot; the guardrail checks every reply.
- **Review and ship.** A session's changes file by file with notes on any line, commit, pull and push; pull requests with checks, threads and drafts, merged from the phone.
- **Start and steer.** Start a session from a goal, a ticket or a past conversation, follow a coordinator's crew, resolve a decision gate, or drive a plain terminal with its key row.
- **Inbox and usage.** Your Mac's notices, and what today, each day and each session cost.
- **Sealed end to end.** Everything between the phone and your Mac is encrypted, so Mesa's relay carries only boxes it cannot open. On the same Wi-Fi or over Tailscale the phone talks to your Mac directly. No account; the Mac has to be awake.

## Mesa on a machine

New in 1.1. Run Mesa on a Linux machine of your own, and use it from the Mac app over SSH. Its sessions and bots go on day and night, also while your Mac sleeps.

- **Connect with one field.** Type `user@address` in **Settings > Machines > Add machine**, say yes to the machine and give your password once. Mesa makes a key of its own and installs itself after your yes. `mesa machines connect`
- **Or let Mesa make one at Google.** Sign in, choose a name and a place, and press Create. It costs money at Google until you delete it, which Mesa does with its disk. `mesa machines create google`
- **Or make one yourself,** with a guide for AWS, Azure and Hetzner.
- **Bring your work.** One press copies your projects, ended sessions, bots, automations, settings and vault, or what you choose of them. Mesa asks before a file that may hold keys goes, the originals stay on your Mac, and bots start there only when you say so. `mesa machines move`
- **Connect your code.** Sign the machine in to GitHub or Bitbucket from your Mac's browser. Git then pulls and pushes in every terminal there, and pull requests work. Nothing of your Mac's sign-ins or keys goes along. `mesa machines code`
- **Its notes on your Mac.** The machine has the vault, and your Mac keeps a copy for reading.

**Tried for real:** a machine at Google Cloud made by hand, with Claude Code and Antigravity. **Not tried for real yet:** one that Mesa makes at Google, the steps for AWS, Azure and Hetzner, Codex on a machine, and a sign-in to GitHub or Bitbucket from one. A company's rules on your Mac do not apply on a machine, and Mesa says so.

## Mesa for a company

Teach one agent, and the whole team has it. Every part is optional, and Mesa is free.

<p align="center">
  <img src="site/img/11-company-guide.webp" alt="The company guide: a list of steps, from rules for agents to inviting your people, beside the question Do you want to share skills and bots?">
</p>

- **Shared skills, bots and notes.** They live in a private repository of yours at GitHub or Bitbucket. A skill your team merges there reaches everyone in the library, and each person picks the bots they want. `mesa library`
- **Rules for agents.** Choose which agents people can start, whether they ask before they act, and what Mesa may use.
- **Shared sessions** that only your own people can open, or none.
- **Work sign-in** before anyone starts an agent in Mesa ([how it works](docs/company-sign-in.md)).
- **A record of the work,** without what people ask or what agents answer ([what is in it](docs/audit-log.md)).
- **Your own server** in your Cloudflare account, if you do not want to use Mesa's ([how to set it up](docs/broker.md#a-broker-of-your-own)).

**To start,** open **Settings > Organization > Set up Mesa for a company**, and try it on one Mac first. Rules, the sign-in and the record need an app that manages your Macs; sharing skills alone does not. [The guide for whoever sets it up](docs/company-setup.md) has every step, and [what people see](docs/company-people.md) is a page of its own.

**What it does not do:** it does not stop a person who controls their Mac. **Not tried for real yet:** a Mac managed by a real device management product, sign-in with Microsoft, Okta or others, a Google Workspace with accounts on a second domain, and [what the guide lists](docs/company-setup.md#not-tried-for-real).

## Features

| | |
| --- | --- |
| **Shared vault** | Project hubs, decisions with confidence, session summaries and a project map, captured as a session goes and read by every agent through the same `mesa-vault` tools. Adds only a few hundred tokens to a session. |
| **Decision model** (optional) | CLEF (free on Cloudflare, about 1,000 decisions a day) or Jev hands each agent the project note that matters for your prompt, spots a session waiting for you when hooks are silent, and sends an agent back once for proof when it says "done" without it. |
| **A vault that stays current** | A new decision can replace an earlier one, search shows what holds now, and Tidy up finds replaced and repeated notes for you to archive. `mesa vault tidy` |
| **Impact** | What Mesa decided for you (a note brought into a prompt, a question the rules missed, a risky command stopped), who decided, how sure, and what happened next. `mesa impact` |
| **Tickets** | Follow a Jira sprint, Linear cycle, ClickUp list or GitHub repo. **Investigate** finds the root cause with proof and leaves the code as it was; **Start goal** finishes the ticket, proven by tests and checks, then commits on a branch and pushes it. |
| **PR reviews** | Every GitHub and Bitbucket pull request that needs you, across projects. Review sessions leave drafts only you can see, never approve or merge, and a re-review marks your earlier comments addressed or not. Reply to or resolve a thread, and merge with squash, merge commit or rebase. |
| **Diff per session** | Each session in its own worktree or branch; the Diff panel shows everything it changed since its base branch, in a folder tree. Leave notes on any line and send them to the agent as one prompt. One session can span several repositories on the same branch. |
| **Prompts as buttons** | A session asking to run a command or make an edit, or asking a question, shows its options as buttons. `mesa prompt`, `mesa answer` |
| **Crews** | A coordinator plans tasks with dependencies and hands each to a worker in its own worktree, on a cheaper model if you like. Workers report done, failed or blocked, ask questions, and merge back. Each is a card in the coordinator's chat to message, stop or give more work, and decision gates wait for your choice. `mesa worker`, `mesa tasks` |
| **Git with an agent** | Commit messages and pull request text written for you, a failed pre-commit hook or a merge conflict handed to an agent to fix, and Discard changes. **Put it on GitHub** creates the repository for a project that is only on your Mac. `mesa git message`, `mesa git resolve` |
| **Terminal or Chat** | Open a session in its own terminal or as a chat, and switch at any time in the same conversation. |
| **Share a session** | Send a link to a sealed copy, without the keys Mesa recognizes. A colleague reads it in a browser or continues from it in Mesa, and it ends after 7 days unless you choose otherwise. It can go to a bucket of your own instead of Mesa's store, which was not tried with a real provider yet. `mesa share` |
| **Handoff** | Pass a session to another agent, in the same tool or a different one, with its goal and a note, before its context fills. |
| **Board** | Every session from every project, working, idle, done or waiting for you, with its branch, pull request, lines changed and last reply. Tile several in a grid; sessions keep running when the app closes. |
| **Office** | A pixel office with one room per project, where every session is a character that types while it works and waves when it needs you. |
| **Never lose a session** | Unread sessions turn green until you open them, sessions a restart closed come back on their own, archived ones wait in Archived, and idle ones can sleep to free memory and wake when you return. |
| **Work apart from personal** | Copy chosen projects, with their notes, sessions and bots, to another profile. You see what goes first, and the originals stay until you remove them. `mesa profile move` |
| **Bring what you have** | Mesa finds your last 30 days of Claude Code and Codex conversations and adopts them as sessions you can resume. |
| **Guardrails** | Risky actions are allowed, asked or blocked, and every block is saved as a Receipt with its evidence. |
| **Automations** | Start a session, ask a bot or run a skill on a schedule in plain words, when a pull request opens, fails a check or gets a review, on a new ticket, a file change or a session state. Each run says what started it. `mesa automations` |
| **Cost and plan limits** | Estimated cost per day, model and agent, from public list prices, and how much of each Claude Code, Codex and Antigravity plan limit is used. Mesa can continue a session once its limit resets. `mesa usage limits` |
| **Cheap by default** | Mesa's own background runs use cheaper models, such as Haiku. |
| **Small things** | Drop a screenshot on a terminal, open a session's dev server from the title bar (`mesa ports`), run a project's checks with short output (`mesa check`), keep the Mac awake while agents work (`mesa awake`), and clean up finished worktrees. |
| **CLI** | Every screen has a `mesa` command with `--json`, so scripts and agents can drive Mesa too. |

<table>
  <tr>
    <td width="33%"><img src="site/img/05-impact.webp" alt="Impact: what Mesa decided and kept for you, and what happened next"></td>
    <td width="33%"><img src="site/img/03c-pr-comments.webp" alt="A PR review with drafts only you can see and earlier comments marked addressed, partly addressed or not addressed"></td>
    <td width="33%"><img src="site/img/04-tickets.webp" alt="A project's Linear tickets with Start session, Investigate and Start goal"></td>
  </tr>
  <tr>
    <td align="center">Impact</td>
    <td align="center">PR reviews</td>
    <td align="center">Tickets</td>
  </tr>
  <tr>
    <td width="33%"><img src="site/img/09b-bot-goals.webp" alt="A bot's goal, Keep CI on main green, with two milestones and their readings against a target"></td>
    <td width="33%"><img src="site/img/08-automations.webp" alt="Automations that start on a failed check, a new ticket, a review and a schedule, with what started each run"></td>
    <td width="33%"><img src="site/img/10-office.webp" alt="The Office: a pixel room for each of three projects, with sessions and bots typing at their desks or resting"></td>
  </tr>
  <tr>
    <td align="center">Bot goals</td>
    <td align="center">Automations</td>
    <td align="center">Office</td>
  </tr>
</table>

## Install

[Download the DMG](https://github.com/guillezorrilla/mesa/releases/latest/download/Mesa_universal.dmg), open it, and drag Mesa to Applications. The first run picks your vault, installs tmux, Obsidian and the session hooks with a click each, adds your projects and starts your first session. Mesa updates itself.

**Needs:** macOS 14 or later, [tmux](https://github.com/tmux/tmux), and at least one agent signed in: [Claude Code](https://docs.claude.com/en/docs/claude-code), [Codex](https://github.com/openai/codex) or Antigravity CLI. [Obsidian](https://obsidian.md) and a decision model are optional.

**Goes well with:** the [ponytail](https://github.com/DietrichGebert/ponytail) plugin for Claude Code and Codex, which steers agents to the smallest change that works; fewer turns means each session re-reads less context.

The `mesa` CLI ships inside the app:

```sh
mkdir -p ~/.local/bin && ln -s /Applications/Mesa.app/Contents/MacOS/mesa ~/.local/bin/mesa
```

**On Linux,** there is the `mesa` command without the app, for Ubuntu 22.04 or newer on x86-64 or arm64. `mesa doctor` then says what the machine still needs, and `mesa update install` updates it.

```sh
curl -fsSL https://github.com/guillezorrilla/mesa/releases/latest/download/install.sh | sh
```

## Quick start

```sh
mesa doctor                                  # check tmux, the agents, Obsidian and the hooks
mesa discover                                # recent Claude Code and Codex conversations on this Mac
mesa open my-app --goal "Fix the flaky login test"
mesa open my-app --from ENG-123 --as goal    # finish a ticket on its own branch
mesa open my-api --with my-web --worktree    # one session in two repositories, one branch
mesa sessions                                # every session, highest attention first
mesa worker my-app "Add the CSV export"      # inside a session: a worker that reports back
mesa handoff <session> --agent codex         # switch agents, keep the context
mesa bots create scout --goal "Keep CI green"  # a bot that stays on the job
mesa phone pair                              # pair the iPhone app by QR
mesa impact                                  # what Mesa decided for you
```

## How it works

`mesa` is one Rust binary (`rust/mesa-cli` over `rust/mesa-core`) that holds all of Mesa's logic, `packages/core` keeps the TypeScript the app's webview and the phone app share, and `apps/desktop` is a [Tauri 2](https://tauri.app) app whose every action runs that same CLI. Each session is a tmux window on the profile's own tmux server, and the agents' hooks report each session's state back. A profile (`~/.mesa/<profile>/`) holds settings, projects and session records; its vault holds what should be remembered.

Terms are defined in [CONTEXT.md](CONTEXT.md), and the decisions behind the design, with their evidence, in [docs/adr/](docs/adr/).

## Privacy

The [privacy policy](https://mesaai.dev/privacy) lists what leaves your Mac, where it goes and what is kept. In short:

- **Local by default.** Your profile, session records, Receipts and vault stay on your Mac. No account and no usage analytics. Once a day Mesa sends an anonymous install ID with its version, so its maker can count installs and updates; `mesa installs off` (or Settings > General) stops it and erases it.
- **Agents run as you,** with your own sign-in. Mesa reads Claude Code's only to ask Anthropic for your plan limits, never stores it, and Settings > Coding Agents > Poll usage turns that off.
- **The decision model is opt-in.** Without a key, Mesa makes no model call. With CLEF or Jev, it sends short, capped excerpts for each decision; the key stays in the macOS Keychain ([what leaves your Mac](docs/decisions.md#what-text-leaves-your-mac)).
- **Your phone** gets only what your Mac seals for it. The relay that carries it sees only boxes it cannot read, and on the same Wi-Fi or over Tailscale the phone skips it.
- **Connections** to Atlassian, Notion, ClickUp, Linear and GitHub keep their tokens in the Keychain. The OAuth broker that hands them over stores and logs nothing ([ADR-0014](docs/adr/0014-oauth-broker-and-keychain-tokens.md)), and you can run your own with `MESA_BROKER_URL`. Slack goes straight from your Mac through an app of your own, with its tokens in the Keychain. On a Linux machine, tokens are files that only your user can open.
- **A machine of yours** is reached over SSH and never through Mesa's service.

## Building from source

Requires Node 24, pnpm 11, Rust stable and tmux.

```sh
pnpm install
pnpm dev          # build core and the Rust mesa, watch core, and launch the app
pnpm verify       # lint, typecheck, test, build: the gate every change passes
pnpm dev:link     # use this checkout's release build as `mesa` (after cargo build --release --manifest-path rust/mesa-cli/Cargo.toml)
```

`MESA_PROFILE=<name> pnpm dev` runs against another profile. Native notifications need a bundled `.app`, so they are off in `pnpm dev`.

## Contributing and security

Bug reports and ideas are welcome as [issues](https://github.com/guillezorrilla/mesa/issues); pull requests from outside are not accepted for now ([CONTRIBUTING.md](CONTRIBUTING.md)). Report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE)
