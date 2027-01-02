// The tour and feature pages introduce a workflow. The corresponding guide shows how to run it.
export const features = [
  {
    id: 'bots',
    name: 'Bots and Slack',
    shot: 'bots',
    title: 'Give your team a bot they can ask in Slack.',
    intro:
      'Scout investigates a missing forecast, checks the fix and brings a pull request back to the team. Its memory, work list and weekly budget stay in Mesa.',
    guide: `## Give your bot a job

Open **Bots** in the sidebar and choose **+**. Pick a template, such as CI failures, Release watcher or Personal assistant, or start with a goal. A template shows what it does and what it reads, and the rules of most start off until you turn them on. Choose a project and an agent. Try a specific goal such as "Keep station imports green and flag any new failures."

In the first chat, review the milestones your bot proposes. Open **Home** to see which items need you, which are running and which are planned. Use **Goals** to check progress. The gear opens the bot's settings: use **Schedule** there to turn on a Heartbeat or a daily, weekly or monthly check-in.

## Connect Slack

For the guided setup, open **Where it can be asked > Slack > Connect** and follow [Connect Slack](/docs/slack). Or use the CLI:

1. Run \`mesa slack manifest --link\` and use the link to create your own Slack app. Install it in the workspace. Create an app-level token with **connections:write** and copy the bot token from OAuth & Permissions.
2. Copy your Slack member ID from your profile. Run \`mesa slack connect --me YOUR_MEMBER_ID\` on the Mac that will run your bot. Paste the two tokens only at the hidden prompts. Mesa checks them and saves them in Keychain.
3. Invite the app into a channel. Mention the app, then the bot name, as in **@Mesa scout Why did forecasts disappear after the deploy?** Include the details in the mention. The app cannot read the rest of the thread.
4. Check \`mesa slack status\` if nothing arrives. Keep the Mac awake. Each thread gets a chat of its own under the bot, and the bot answers in the thread.

## Choose who can ask

Only you can ask by default. Use \`mesa slack askers add MEMBER_ID\` for someone you trust. Their requests reach an agent running with your access. Use a read-only bot for questions, set a weekly budget and pause the bot when you need to.

Review [the bot inbox](/docs/bot-work) and [set up milestones and schedules](/docs/goals). For tickets, enable Asks and add the label \`bot:scout\`. On a supported ticket or pull request start a comment with \`@mesa scout\`. Review any proposal to change the bot's own settings before applying it.`,
  },
  {
    id: 'sessions',
    name: 'Sessions and workers',
    shot: 'office',
    title: 'Split the job across agents.',
    intro:
      'Put a worker on the importer and another on regression tests. Each gets a separate checkout. Their coordinator collects the results and brings you the decisions.',
    guide: `## Start a session

Select a project and start a session with a goal. Choose Claude Code, Codex or Antigravity CLI. Select a worktree when another session is changing the same files. Use \`mesa open api --with web --worktree\` when one change spans two registered projects.

The Session Board shows which work needs you. Open a session to answer a prompt, or open **Office** for a live view of each project. Close the window and sessions keep running in tmux while the machine is awake.

## Coordinate work

Ask the first agent to plan the tasks and their dependencies. From that session, \`mesa worker api "Test both station ID formats"\` starts a worker in a separate worktree. Workers inherit the parent's agent unless you choose another. A worker reports done, failed or blocked. Open its card in Chat to inspect the work, answer a question or send the next task.

## Hand off a conversation

Run \`mesa sessions\` to find the session ID. Write what you verified and what remains in handoff.md. Use \`mesa handoff ID --agent codex --note handoff.md\` to give the next agent the goal and a note. Save lasting decisions in the vault first.`,
  },
  {
    id: 'chat',
    name: 'Chat and Terminal',
    shot: 'chat',
    title: 'Find the turn that changed the plan.',
    intro:
      'Search a long conversation, open a tool call and inspect the file edits. Switch to Terminal when you want to drive the agent directly.',
    guide: `## Inspect the work

Use the Chat and Terminal controls or Cmd+Shift+J. If the agent is busy, wait for the turn to finish or confirm the interruption. In Chat, expand a group of steps, then a command to inspect the input and output the agent recorded. Review file changes in the side pane.

While the agent works, its updates appear between the steps, each command says what it is for and a timer runs until the turn ends. Select a file a step read or changed to open it beside the chat.

## Check queued messages

Open **Session actions** to check messages waiting for an agent hook. You can remove a message before delivery. If you see **Check delivery**, inspect the conversation before sending again.

Messages and worker reports leave your Terminal draft untouched. Supported Codex terminals can receive messages while idle. Update the session hooks for delivery during a turn.

## Keep your place

Pin a message, quote the part you want to change or edit a queued prompt before delivery. Drafts and attachments stay with their session. On supported turns, start a new session from that point.`,
  },
  {
    id: 'logs',
    name: 'Cloud logs',
    shot: 'logs',
    title: 'Take a production error straight to the code.',
    intro:
      'Compare an error spike with a deploy, inspect the failing requests and ask your agent what they have in common. Start the fix with the evidence attached.',
  },
  {
    id: 'tickets',
    name: 'Tasks and tickets',
    shot: 'ticket',
    title: 'Start with the issue your team already wrote.',
    intro:
      'See Jira, Linear, ClickUp and GitHub Issues together. Open a ticket and choose whether to investigate it or start the implementation.',
    guide: `## Follow a backlog

Connect a tracker in **Settings > Connections**. Open **Tasks**, pick a source, and choose a sprint, cycle, list or repository. Use **Assigned to me** to narrow the list.

Switch to **Board** to see the columns your team set up in Jira, Linear or ClickUp, or Open and Closed for GitHub. Cards show their epic, project or milestone. Group by one of them to add a row for each and keep the columns. Drag a card to another column to change its status in the tracker. If you connected Jira before Mesa 1.9.1, connect it again to see its columns.

## Start from a ticket

Select a ticket to read the conversation and activity. Choose **Start session** and the project. **Investigate** asks for a cause and evidence without changing code. **Start goal** asks the agent to implement and check the change, commit on a branch and push it. Check the project and permissions before starting.

For a registered project with a connected tracker, the command is \`mesa open my-app --from ENG-123 --as goal\`. Open the linked session from the ticket to follow progress.`,
  },
  {
    id: 'api',
    name: 'API Studio',
    shot: 'api',
    title: 'Test the API your agent just changed.',
    intro:
      'Bring your Postman collections, send a request and check the answer. When a check fails, ask an agent why and start the fix in the project that holds the code. API Studio is in beta.',
    guide: `## Bring your requests

Open **API Studio** in the sidebar and choose **Import**. It reads Postman collections and environments, OpenAPI files, cURL commands and exports from Insomnia, Hoppscotch, Thunder Client, SoapUI, ReadyAPI and JMeter. RAML, Smithy and AsyncAPI files work too.

Review the preview before you add anything. It counts what could not come over, and credentials are cleared. Supported Postman tests become checks you can edit. Scripts never run. Choose **Save all** to keep the collection on your Mac.

To start from nothing, choose **New**. **New protocol request** covers GraphQL, gRPC, WebSocket, Socket.IO, MQTT, Kafka, SSE, SOAP and MCP.

## Send and check

Pick an environment, then **Send**. Type \`{{\` in a field to choose a variable such as the base address or a station ID. Requests go out from this Mac.

The tokens and passwords you type in **Authorization** are encrypted with a key in your Keychain and stay out of the library, exports and shared links. They go only to the address you typed them for.

Open **Tests** and choose **Generate tests** for suggestions from the last response and your OpenAPI file. Edit one before adding it. **Run on response** checks the answer you already have without sending again.

## Ask why it failed

Choose **Ask about response** and review what the agent will read. Recognized credentials are masked, but check the rest yourself. **Fix in code** starts a session in the project that holds the code.

When a session changes routes or an OpenAPI file, Mesa prepares the matching requests above its chat. Nothing is sent until you choose **Send**. The **Repository** tab under Tests finds the project's own tests for a request.

## Run a whole collection

Open **Collection runner**, choose the requests and add rows from a CSV, JSON or Excel file. Results show which check failed on which row. Run only the failures again, or export JUnit or HTML.

In a script, \`mesa api run\` reads the collection as JSON and exits with an error when a step fails. See [the API commands](/docs/cli#mesa-api-run).

## Work without the real server

Save a response as an example, then open **More API tools > Mock server** to have Mesa answer with it on your Mac. Add a delay or an error to see how your app copes.

**Capture traffic** passes your app's calls to one address you approve and turns them into requests. **Local automation** repeats a check against a mock and records when it fails or recovers.

## Share a request or a collection

**Share** makes an encrypted link to one request. Read the preview first: anyone with the link can open it until it expires or you revoke it. To hand over whole collections, choose **More API tools > Handoff** and create the file in a Git checkout. Values, hosts and credentials stay out of it.`,
  },
  {
    id: 'reviews',
    name: 'Git and reviews',
    shot: 'reviews',
    title: 'Review the patch while the context is fresh.',
    intro:
      'Find the GitHub and Bitbucket pull requests waiting for you. See which bot or session worked on each one and send feedback on the exact lines that need attention.',
    guide: `## Check a session

Open the Git panel in a session. **All changes** compares the checkout with its base, including committed work and pending edits. Expand a file, add notes on the lines you want changed and send them together. Mark a file viewed to fold it until it changes.

Use Files to search the checkout, open a file or preview a page. Check the branch before committing. Ask an agent to draft a commit message or investigate a failed hook.

## Review a pull request

Open **Reviews** and select **Your turn**. Check the author, checks and changes. **Start review** opens a review session. Its findings stay in drafts until you choose what to post. Open the Session column to follow a review in progress.

After the author pushes, review again to check which comments were addressed. Read the latest diff and checks before resolving a thread or merging.`,
  },
  {
    id: 'automations',
    name: 'Automations',
    shot: 'automations',
    title: 'Put the repeat work on a schedule.',
    intro:
      'Wake a bot after a failed check, refresh notes every morning or start a session when a ticket changes. See the rule and its run history side by side.',
    guide: `## Set up a rule

Open **Automations > Add automation**. Pick a project and a trigger such as a schedule, file change, session state, pull request or ticket event. Choose an action and keep the approval step for work you want to review.

Save the rule. Install the background scheduler separately if it is off. Keep the machine awake when a run is due.

## Check a run

Select a rule to see its run history. **Needs you** surfaces approval requests, failures and held runs. Inspect the reason before approving or resuming. Disable the rule to stop future runs.`,
  },
  {
    id: 'vault',
    name: 'Project memory',
    shot: 'vault',
    title: 'Every agent remembers your project.',
    intro:
      'Write down why station IDs keep their leading zeros. The next session can find that decision, even when you switch from Claude Code to Codex.',
    guide: `## Keep a decision

Choose a vault during setup. Mesa stores notes as local Markdown. Open it in Mesa, Obsidian or your editor. Keep the reason beside a decision so an agent can tell when it applies.

\`mesa vault save decision --project lantern-cove --title "Station IDs" --decision "Keep leading zeros" --rationale "Shared links use the original ID"\`

## Find it in another session

Open **More > Vault**, search for "station" and select the note. Or use \`mesa vault context lantern-cove --json\` followed by \`mesa vault search station --project lantern-cove --json\`. Use the returned path with \`mesa vault read PATH\`.

Import selected material from Jira, Confluence, Notion, ClickUp, Linear or GitHub. Check which project and vault will receive it before importing. When a decision changes, supersede it and use **Tidy up** to review older notes before archiving them.`,
  },
  {
    id: 'decisions',
    name: 'Faro and Advisors',
    shot: 'proof',
    title: 'See why an agent got that advice.',
    intro:
      'Faro can surface a relevant note or ask for evidence. An Advisor bot can check a plan. Impact shows the decision, its confidence and what happened next.',
    guide: `## Choose how much help to use

Faro uses rules by default. In **Settings > Smarter decisions**, optionally choose Jev or CLEF and supply a key. A hosted model receives the text needed for that judgment. Review [what leaves your Mac](/privacy) before enabling it. The model can abstain.

## Ask an Advisor

In **Bots > New bot > Advisor**, choose the projects and how much the Advisor should do. New sessions ask it for a decision with \`mesa advisor ask\`. The answer and its reason come back to the session. Permissions and decisions that need your judgment still come to you.

- **Questions only** is the default. Sessions ask when they need a decision.
- **Plan review** also checks plans before work starts. Mesa can block edits in Claude Code. Other agents are asked to wait.
- **Team lead** also checks for overlapping work, assigns tasks to workers and follows their reports when asked or notified.

For example, \`mesa bots create sage --template advisor --advisor-mode lead --advises lantern-cove,my-app\` gives two projects a lead. No pull request or schedule is needed. Existing Advisors keep their checks.

## Check the outcome

Open **Impact** in the title bar. Choose a period, expand a session and read the question, the answer and the next event. Mark a mistaken decision **Not right**. Use \`mesa impact --json\` to inspect the report from the CLI.`,
  },
  {
    id: 'usage',
    name: 'Usage and limits',
    shot: 'usage',
    title: 'See which sessions used your budget.',
    intro:
      'Check plan limits, compare daily token use and estimated costs, then narrow the chart to a single session.',
    guide: `## Read the numbers

Select **Cost** in the title bar. Switch between cost and tokens, then choose 7, 30 or 90 days. Use the session picker to narrow the report. Mesa estimates API costs from the tokens Claude Code, Codex and Antigravity record. A subscription bill can differ.

When you check usage, Mesa looks for new prices on models.dev once a day and applies them to past sessions too. Your profile's \`usage.prices\` overrides take priority. Offline, Mesa uses its last saved prices or the built-in list. A model without a known price shows as **n/a** and the total leaves it out.

## Plan the next run

Check the windows under **Plan limits** and when each resets. A missing reading means unknown. Use \`mesa usage limits --refresh --json\` to request a fresh reading. Configure cost alerts in Settings. A bot's weekly budget is a separate control in its settings.`,
  },
  {
    id: 'sharing',
    name: 'Session sharing',
    shot: 'share',
    title: 'Share the investigation with the next person.',
    intro:
      'Send an expiring link to a snapshot of the conversation and its changes. A teammate can read it in a browser or continue the work in Mesa.',
    guide: `## Preview what leaves the Mac

Open a session's actions and choose **Share**. Pick the turns, whether to include the diff, the store and the expiry. Check the preview. Mesa removes keys it recognizes, but other sensitive text may remain. Inspect the conversation and code yourself.

Share a coordinator to send its whole Crew in one link. Check which sessions are included. The reader can switch between their conversations, reports and changes.

## Control the link

Mesa encrypts the copy on your Mac. Anyone with a standard link can read it until it expires, so send the whole link only to the intended recipients. The default is seven days. Stop sharing from the session to end access early. A recipient may already have saved a copy.

For your own bucket, set it up in **Settings > Sharing** and test access before sharing. Company policy can restrict or disable sharing.`,
  },
  {
    id: 'machines',
    shot: 'machines',
    name: 'Remote machines',
    title: 'Let the work run while your Mac sleeps.',
    intro:
      'Connect a Linux machine over SSH. Start sessions and bots there, close the laptop and return to the same work.',
    guide: `## Connect a machine

Open **Settings > Machines > Add machine**. Enter the SSH address, check the host identity and approve the installation. Alternatively, create a VM in your Google Cloud, AWS or Azure account. The provider bills you until you delete the resources.

## Move selected work

Choose projects, ended sessions, bots, automations and vault content to copy. Inspect files that might contain secrets. The originals stay on the Mac. Sign in to your code host on the destination and start the bots you want there.

## Check the destination

Select the machine in Mesa before starting a session. A remote session keeps running on the remote host. A session started on your Mac still needs your Mac awake. Company rules on the Mac do not automatically apply on Linux.

A manually provisioned Google Cloud machine was tried with Claude Code and Antigravity. Verify provider provisioning, Codex and remote code-host sign-in in your environment before rollout.`,
  },
  {
    id: 'iphone',
    name: 'Mesa for iPhone',
    shot: 'phone',
    title: 'Answer the question holding up a session.',
    intro:
      'Your Mac runs the agents. Your iPhone shows who needs you, lets you review changes and tracks usage across sessions.',
    guide: `## Pair with a Mac

[Request TestFlight access](/download#iphone) and install the private beta. Keep your Mac awake, open **Settings > Phone** or run \`mesa phone pair\`, then scan the QR code with Mesa on your iPhone. Keep the pairing code private.

## Work away from your desk

Open **Agents** and filter by project, Mac or unread status. Select a session under **Needs you** to read the question and answer it. Check the exact command before allowing it. Send a follow-up, add a note to a changed line or review checks in **Work**. Open **Usage** for estimated costs and plan limits.

Open a bot under **Agents** to start or continue a chat with it, or to pause it. Open one of its items to read its history, answer its question or write a comment. What you type is kept until your Mac has it. **Schedule** shows when the bot works by itself and how that went, and **Purpose and memory** what it knows. Both are changed on your Mac.

Open a group under **Agents** to read its chat, see which bot is on what, write to one bot or everyone, or stop their turns.

The connection is encrypted end to end. On the same network or over Tailscale the phone can connect directly. If updates stop, check that the paired Mac is awake and online.`,
  },
  {
    id: 'enterprise',
    name: 'Enterprise',
    shot: 'enterprise',
    title: 'Give the team the same starting point.',
    intro:
      'Share skills, bots and project notes through your private GitHub or Bitbucket repository. Choose which agents people can run and what requires approval on managed Macs.',
    guide: `## Start with one Mac

Open **Settings > Organization > Set up Mesa for a company**. Choose rules for agents, a company library, sharing restrictions, work sign-in and an audit log as needed. Pilot the setup before distributing it. [Read the setup guide](/docs/company-setup).

## Share the library

Use a private GitHub or Bitbucket repository. Review proposals as pull requests. People can opt into shared bots. The library can work without device management.

## Set the limits

Use your Mac management system for enforced settings, work sign-in and the audit log. The log records activity such as commands and project names. It omits prompts and replies. These controls apply within Mesa on managed Macs. They cannot stop someone who controls the machine or enforce policies on a separate Linux host.

Use your own Cloudflare account to run the Broker if required. Test your identity provider, device management and sharing rules before rollout. [Contact us](mailto:support@mesaai.dev) with deployment questions.`,
  },
];
