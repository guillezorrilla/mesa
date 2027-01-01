// Features that arrived over many change files. The changelog shows each as one entry, in the
// release that introduced it, and folds the notes its `notes` pattern finds beneath it.
export const launches = {
  '1.9.0': [
    {
      name: 'API Studio',
      beta: true,
      summary:
        'Test your APIs inside Mesa. Import from Postman, OpenAPI and other tools, send requests, check the answers and run whole collections. When something fails, ask an agent and start the fix in your code.',
      href: '/features/api',
      notes:
        /API Studio|Postman|Collection runner|local API flow|^Run a collection|^Browser tests from|^A collection with captures|^New request opens/,
    },
  ],
  '1.2.0': [
    {
      name: 'Tasks',
      summary:
        'See your open tickets from Jira, Linear, ClickUp and GitHub in one list or board, and start a session from any of them.',
      href: '/features/tickets',
      notes:
        /^Tasks lists|in Tasks has|^`mesa tickets`|^The Tasks board|^Start session on a ticket/,
    },
    {
      name: 'Cloud machines in three steps',
      summary:
        'Make a Linux machine at Google Cloud, AWS or Azure from Mesa, sign it in to your code and bring your projects, sessions and bots along.',
      href: '/features/machines',
      notes:
        /^(A machine (at|can)|Connect your code|With two GitHub|Connect a machine|Signing a machine|The page for a Bitbucket|Bring your work|While (Mesa makes|a machine)|The copy to a machine|The first session on a new|The machine window|On a machine|Moving (to a|projects))/,
    },
    {
      name: 'Pull request reviews inside Mesa',
      summary:
        'Review a whole GitHub or Bitbucket pull request in Mesa. Comment on lines, decide on what an agent found, see what changed since your last review and merge.',
      href: '/features/reviews',
      notes:
        /pull request|^(Reviews?|Reviewing|Finish a review|New since|Cancel a question|Decide on) /i,
      except: /^(Git and Checks|The file lists)/,
    },
    {
      name: 'Files and code editor',
      summary:
        'Open, edit and search the files of a project or session in tabs, with previews for PDFs, images, tables, diagrams and notebooks.',
      href: '/docs/files',
      notes:
        /^The file lists|^Files open in|^The Files tab|^PDFs, sounds|^Find anything in your files|^Markdown files open/,
    },
  ],
  '1.1.0': [
    {
      name: 'Mesa for companies',
      summary:
        'Share skills, bots and notes through a private repository, ask for a work sign-in, lock settings on managed Macs and keep an audit log.',
      href: '/enterprise',
      notes: /compan(y|ies)|^Audit log/i,
      except: /^The phone's connection/,
    },
    {
      name: 'Remote machines',
      summary:
        'Run sessions and bots on a Linux machine over SSH, from the same app. Copy your work there and let it run while your Mac sleeps.',
      href: '/features/machines',
      notes:
        /^Set up a machine|^Mesa runs on Linux|^Move this Mac|^Machines:|^The guide for a Google|^When a machine|^Setting up a machine/,
    },
    {
      name: 'Session sharing',
      summary:
        'Send a session as an encrypted link that expires. A teammate can read it in a browser or continue it in Mesa.',
      href: '/features/sharing',
      notes: /^Share a session|^Share from the app|^Your own bucket|^`mesa share/,
    },
    {
      name: 'Antigravity',
      summary:
        'Use Antigravity wherever Claude Code and Codex work, for sessions, workers and bots.',
      href: '/docs/agents',
      notes: /^Antigravity works/,
    },
  ],
  '1.0.0': [
    {
      name: 'Bots',
      summary:
        'Give a named agent a goal and a memory. It works on a schedule, a pull request or a ticket, and answers your team in Slack.',
      href: '/bots',
      notes: /^(Bots?|A bot's|Starter bots|Ask a bot|New bot)\b|Slack|^Bots that ask first/,
    },
    {
      name: 'Advisor',
      summary:
        "Let one bot answer your sessions' questions and check their plans and pull requests.",
      href: '/features/decisions',
      notes: /^Advisor/,
    },
    {
      name: 'Plan limits',
      summary:
        'See how much of each Claude Code, Codex and Antigravity plan is used and when it resets.',
      href: '/features/usage',
      notes: /^Plan limits/,
    },
    {
      name: 'Office',
      summary: 'Watch your sessions as characters in a pixel office, with one room per project.',
      href: '/features/sessions',
      notes: /^(The )?Office/,
    },
  ],
  '0.8.0': [
    {
      name: 'Cloud logs',
      summary: 'Read the Google Cloud logs and errors of your projects with your own sign-in.',
      href: '/features/logs',
      notes: /^Cloud Logs/,
    },
  ],
  '0.7.0': [
    {
      name: 'Chat',
      beta: true,
      summary:
        'Read and answer a Claude Code or Codex session as a chat, with its steps, prompts and slash commands, and switch back to Terminal at any time.',
      href: '/features/chat',
      notes: /\bchat\b|Structured/i,
      except: /^(Lighter sessions|Agent hooks)/,
    },
  ],
  '0.5.0': [
    {
      name: 'Mesa for iPhone',
      beta: true,
      summary:
        'Follow your sessions from your phone. Answer prompts, start work, review pull requests and check usage while your Mac runs the agents.',
      href: '/features/iphone',
      notes: /phone/i,
    },
  ],
  '0.4.0': [
    {
      name: 'Workers and Crew',
      summary:
        'Let one session split a job across workers in their own worktrees. They report back, ask questions and wait for your decisions.',
      href: '/features/sessions',
      notes:
        /worker|Crew|Child reports|child reports|^Decision gates|^Resolve decision gates|^Plan work as tasks|coordinator/,
      except: /^(Sleeping sessions|Inside a session)/,
    },
    {
      name: 'Review notes',
      summary: "Write notes on the lines of a session's diff and send them to the agent together.",
      href: '/docs/changes',
      notes: /[Rr]eview notes|^Notes on the Session diff|^Notes list|^Send notes/,
    },
  ],
  '0.3.0': [
    {
      name: 'Reviews',
      summary:
        'See the GitHub and Bitbucket pull requests waiting for you, and start a session that reviews one and leaves its findings as drafts.',
      href: '/features/reviews',
      notes: /^(Reviews tab|Pull request|PR review|Safer review)/,
    },
    {
      name: 'Impact',
      summary: 'See what Mesa decided for your sessions, what it kept and what happened next.',
      href: '/features/decisions',
      notes: /Impact/,
    },
  ],
};
