[![Mesa. Your coding agents in Slack.](site/img/og.jpg)](https://mesaai.dev)

<p align="center">
  Give a bot a job in Slack. Follow its work on your Mac. Answer from your iPhone.<br>
  Mesa runs <strong>Claude Code, Codex and Antigravity CLI</strong> with your own sign-ins and a shared memory of your projects.
</p>

<p align="center">
  <a href="https://github.com/guillezorrilla/mesa/releases/latest/download/Mesa_universal.dmg"><strong>Download for Mac</strong></a>
  &nbsp;&middot;&nbsp; <a href="https://mesaai.dev/bots">Explore Bots</a>
  &nbsp;&middot;&nbsp; <a href="https://mesaai.dev/docs">Documentation</a>
  &nbsp;&middot;&nbsp; <a href="https://mesaai.dev/download#linux">Linux CLI</a>
  &nbsp;&middot;&nbsp; <a href="https://forms.gle/NT6UXQe61MiSM7P26">iPhone beta</a>
</p>

<p align="center">
  <a href="https://github.com/guillezorrilla/mesa/actions/workflows/ci.yml"><img src="https://github.com/guillezorrilla/mesa/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/guillezorrilla/mesa/releases/latest"><img src="https://img.shields.io/github/v/release/guillezorrilla/mesa?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-lightgrey?logo=apple" alt="macOS 14 or later">
</p>

## New in 1.9

- **[API Studio](https://mesaai.dev/features/api)** (beta): import your Postman collections, test a request and start the fix in the project that holds the code.
- **[A board like your tracker](https://mesaai.dev/docs/tickets)**: Tasks shows the columns your team set up in Jira, Linear or ClickUp, and keeps them when you group by epic.
- **[Chat as it happens](https://mesaai.dev/docs/chat)**: read what an agent says and does while it works, and open the files it touches beside the chat.
- **[Fix a bot's finding](https://mesaai.dev/docs/bot-work)** in a session of your own, in a new worktree.

[Every release](https://mesaai.dev/changelog)

## Bots and Slack

<a href="https://mesaai.dev/bots"><picture><source media="(prefers-reduced-motion: reduce)" srcset="site/img/bots.webp"><img src="site/demo/scout.gif" alt="Scout opens the commands behind a reply, checks goals and looks up a forecast in Chat."></picture></a>

> **Maya in #incidents** &nbsp; @Mesa scout Why did forecasts disappear after the deploy?

Scout finds 412 failures. The importer saved `LC-04` as `LC-4`. A decision in the project vault explains why the public ID must stay stable. Scout checks both formats, then asks whether to open a pull request.

Give your own bot a standing goal, choose who can ask it for help, and set a weekly budget. A bot can work from a Slack mention, a ticket, a pull request or a schedule. Its chat, memory and work list stay together.

**[Watch Scout at work](https://mesaai.dev/bots#watch)** · [Connect Slack](https://mesaai.dev/docs/slack) · [Create a bot](https://mesaai.dev/docs/bots) · [Schedule a check-in](https://mesaai.dev/docs/goals)

## From a production error to a patch

<table>
<tr>
<td width="50%" valign="top">

**Investigate Cloud logs**

Compare a spike with a deploy. Ask your agent about a group of Google Cloud errors, then choose **Fix in session**. [Watch the investigation](https://mesaai.dev/features/logs#watch).

[![Cloud logs with an error group selected, its stack trace and the option to start a fix](site/img/logs.webp)](https://mesaai.dev/docs/logs)

</td>
<td width="50%" valign="top">

**Inspect the conversation**

Search earlier turns, expand commands and edits, or switch to Terminal. Keep drafts and attachments as you move between sessions.

[![Find in Chat highlights the forecast question and reply](site/img/chat.webp)](https://mesaai.dev/docs/chat)

</td>
</tr>
<tr>
<td valign="top">

**Start with a ticket**

Follow Jira, Linear, GitHub Issues and ClickUp together, on a board with your team's own columns. Ask for an investigation or start the implementation on a branch.

[![A Jira ticket open beside the Tasks list](site/img/ticket.webp)](https://mesaai.dev/docs/tickets)

</td>
<td valign="top">

**Review before posting**

Check GitHub and Bitbucket pull requests, inspect draft findings and send line notes back to the agent in one prompt.

[![Reviews lists pull requests waiting on you, with file counts and checks](site/img/reviews.webp)](https://mesaai.dev/docs/reviews)

</td>
</tr>
</table>

## Test the API your agent just changed

Bring your Postman collections, or start from the routes a session changed. Send a request, check the answer and ask an agent why it failed. **Fix in code** starts a session in the project that holds the code.

[![API Studio sends a forecast request and all four checks pass on the response](site/img/api.webp)](https://mesaai.dev/docs/api)

API Studio also imports OpenAPI, Insomnia and other formats, and speaks GraphQL, gRPC, WebSocket, MQTT, Kafka and MCP. Run a collection over a spreadsheet, answer calls from a mock server and share one request as an encrypted link. Saved tokens stay encrypted on your Mac. It is in beta.

[Explore API Studio](https://mesaai.dev/features/api) · [Move from Postman](https://mesaai.dev/docs/api#bring-your-requests) · [Run it from the CLI](https://mesaai.dev/docs/cli#mesa-api-run)

## Every agent remembers your project

Save the decision once. A new agent can find the reason for it even after a handoff. The vault is plain Markdown on your machine. Read it in Mesa, Obsidian or your editor, and bring in selected notes from Jira, Confluence, Notion, GitHub, ClickUp and Linear.

[![A Vault search opens the decision to preserve station IDs and the reason behind it](site/img/vault.webp)](https://mesaai.dev/docs/vault)

**Faro** can surface a relevant note and ask for evidence when a session claims to be done. **Advisors** check plans and pull requests. **Impact** shows which decisions reached a session, how confident Mesa was and what happened next.

In a [paired evaluation](docs/spikes/decision-assistance-evaluation.md#paired-workflows), Claude Code solved 12 of 12 runs with decision assistance and 0 of 12 without it. The six tasks each depended on a convention recorded in a project note.

[How decisions work](docs/decisions.md) · [See Impact](https://mesaai.dev/features/decisions) · [Share a session](https://mesaai.dev/docs/sharing)

## Run a crew across projects

Give one agent the goal and let it start workers in separate Git worktrees. Watch for questions, permission requests and blockers on the Session Board, or open the Office to see each project as a room.

[![The Office shows eight sessions across three projects, each at its own desk](site/img/office.webp)](https://mesaai.dev/docs/sessions)

| | |
| --- | --- |
| [Automations](https://mesaai.dev/docs/automations) | Trigger work from a schedule, file change, ticket or PR event. Review approvals and run history beside the rule. |
| [Usage](https://mesaai.dev/docs/usage) | Check subscription limits and resets, compare daily token use and see estimated costs by model and session. |
| [Remote machines](https://mesaai.dev/docs/machines) | Run bots and sessions on Linux over SSH while your Mac sleeps. Bring your own host or create one in Google Cloud, AWS or Azure. |
| [Session links](https://mesaai.dev/docs/sharing) | Preview an encrypted snapshot, choose whether to include the diff and set an expiry. Share a coordinator to send its whole Crew. A teammate can read it in a browser or continue in Mesa. |
| [Enterprise](https://mesaai.dev/enterprise) | Share skills, bots and notes in a private repo. Configure work sign-in, approval rules and audit records on managed Macs. |

## Mesa for iPhone

<table>
<tr>
<td width="30%"><img src="site/img/phone-agents-dark.webp" alt="Sessions grouped by who needs an answer, who is working and who is done"></td>
<td width="30%"><img src="site/img/phone-usage-dark.webp" alt="Costs and plan limits on iPhone"></td>
<td>

**Your Mac keeps working while you're away.**

Filter sessions by project, answer questions and approve or deny commands. Review a diff, leave a note on a line or check your plan limits.

Pair by QR from **Settings > Phone**. Keep the Mac awake. Traffic between the two devices is encrypted end to end.

[Request the TestFlight beta](https://forms.gle/NT6UXQe61MiSM7P26) · [Pair your phone](https://mesaai.dev/docs/iphone)

</td>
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
mesa handoff SESSION_ID --note handoff.md --agent codex
mesa bots create scout --goal "Keep CI green"  # a bot that stays on the job
mesa phone pair                              # pair the iPhone app by QR
mesa impact                                  # what Mesa decided for you
```

[Search all CLI commands](https://mesaai.dev/docs/cli) · [Troubleshooting](https://mesaai.dev/docs/troubleshooting) · [Changelog](https://mesaai.dev/changelog)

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
pnpm site         # rebuild the static website and guides
pnpm site:releases # refresh published changelog pages (full history and gh)
pnpm dev          # build core and the Rust mesa, watch core, and launch the app
pnpm verify       # lint, typecheck, test, build: the gate every change passes
pnpm dev:link     # use this checkout's release build as `mesa` (after cargo build --release --manifest-path rust/mesa-cli/Cargo.toml)
```

`MESA_PROFILE=<name> pnpm dev` runs against another profile. Native notifications need a bundled `.app`, so they are off in `pnpm dev`.

## Contributing and security

Bug reports and ideas are welcome as [issues](https://github.com/guillezorrilla/mesa/issues); pull requests from outside are not accepted for now ([CONTRIBUTING.md](CONTRIBUTING.md)). Report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE)
