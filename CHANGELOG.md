# Changelog

Each version's changes, newest first, in the [Keep a Changelog](https://keepachangelog.com/) style: Added, Changed and Fixed. Each user-visible pull request adds a change file under [changes/](changes/README.md), and `pnpm release:version` collects them into the version's section, which the release publishes as its notes and Mesa shows in its Notifications menu ([docs/release.md](docs/release.md)). To reword a note, edit its change file, not the bump pull request. Sections up to 0.2.11 were written from pull request titles and stay as they were.

## 1.6.4 - 2026-12-28

### Added

- Type / in Chat to see the current session's commands and skills. The menu refreshes when you reopen it and marks commands that need Terminal. (#1851)

## 1.6.3 - 2026-12-27

### Added

- Bot monitors can now check several sources on one schedule. In New bot, choose or type a tool, edit when each scheduled rule runs, or create a ticket view from the dropdown. (#1848)

### Changed

- New Ticket triage bots check for changes daily at 09:00 and suggest updates in chat unless you opt in to automatic edits to related ticket descriptions and links. New Pull request review bots run when your review is requested and no longer include a Friday check-in. (#1848)

## 1.6.2 - 2026-12-27

### Added

- Bots now has four Monitoring templates for Bitrise, Jenkins, Sentry and Google Cloud. You can also add a monitor to any bot from Schedule, choose the days it checks and tell it how to respond. (#1846)

### Changed

- Choose Questions only, Plan review or Team lead when creating an Advisor for your projects. New Advisors settle questions without waiting for a pull request and come with no scheduled reports. (#1844)

### Fixed

- The daily cost chart now shows every model by name in the legend and on hover, even when you use more than eight models. (#1845)

## 1.6.1 - 2026-12-27

### Added

- Chat can help you refine a draft, set a session goal, ask a side question, and browse MCP tools, memory, sessions, pins and changed files. See all shows the files recorded in a reply, even after the checkout changes. Chat restores the model and effort from a resumed Claude conversation when available. The side pane starts with horizontal tabs, and you can right-click to switch to vertical. (#1842)
- In Session details, test a question against the project's vault passages without calling a model or changing the session. Open a saved note in Obsidian or try a failed capture again. (#1839)
- Open a newly captured vault note to check a matching excerpt from the original conversation. Test recall can also find related English words on supported Macs and shows which words matched. (#1840)

### Fixed

- Long sessions open on your phone even when one line of terminal output is several megabytes. Send photos to Claude Code, Codex and Antigravity, and change the model and effort above the reply box in live Chat sessions. These changes need an updated Mac. With an older Mac, you can still send text when history is too large. (#1841)
- Vault capture keeps another session's decision intact when a title matches. It skips exact repeats and leaves child reports and messages from other sessions out of the conversation it saves. (#1838)
- Vault capture keeps your answers to Claude Code questions and skips command results so long command output no longer crowds out your messages or triggers capture on its own. The full output stays in session history. (#1837)
- When you save a new decision or Mesa captures one, its project link now opens a project page even if you have never generated a brief. Existing pages stay untouched. (#1836)

## 1.6.0 - 2026-12-27

### Added

- Chat with Advisor in General and choose which projects it advises. Ticket triage and Bug investigation can watch one saved view, and Ticket triage can draft updates for related tickets each day at 09:00. (#1832)
- Crew shows which workers touched the same paths. Preview their committed changes together and run your approved project check before merging into the parent checkout. (#1825)
- Collapse or expand a session's Crew in the sidebar. The header shows how many child sessions are working even when the list is collapsed. (#1826)
- Doctor and other hook notices now show which agents and events need an update. Choose Update hooks to apply the changes, then Mesa rechecks the hooks and shows any Codex approval steps. (#1824)
- In Impact, mark a suggestion Helpful, Wrong, Irrelevant or Outdated and undo your feedback. Review a correction before saving it for matching tasks in one project, or open an existing fix when a failure repeats. (#1830)
- Find and pin messages, quote them into your draft, copy Markdown and wrap long code lines on iPhone. In Chat, inspect a tool's input and output, follow the plan, and see model, time and token counts when the agent provides them. (#1801)
- The iPhone app shows your sessions, Inbox, pull requests and usage as soon as it opens, with how old they are, while it asks your Mac again. In Settings, a Mac's Connection now opens a screen that says how the line is doing and the usual time of a call, with Copy for a bug report. (#1757)
- Answer several Claude Code questions together, edit text files in the session's checkout and attach up to four photos to one reply from your iPhone. If the file changed on the Mac, Mesa keeps your draft so you can review it. (#1799)
- Manage automations from Work on your phone. Switch rules on or off, review their last ten runs, or run one now. In Agents, open a bot to see what needs your attention and continue its Home chat. (#1822)
- Cite an imported passage on a decision in Vault. Mesa checks it on refresh and brings changes, unavailable sources and possible conflicts to the Session Board. Review them there or in Tidy up, with the original evidence and history intact. (#1831)
- Crew shows which acceptance criteria passed, failed, went stale or still need a check, with the tested revision and a path to the local evidence. Only required checks hold up dependent tasks. (#1819)
- Pin project decisions to a task in Crew. Workers and their successors receive the current rules and a warning when a source changes or disappears. (#1821)

### Changed

- Chat opens wider, with a two-row composer, quick access to Files and Git, and inline previews of recorded edits. Right-click the side pane header or icons to choose a vertical strip or a horizontal row in both Chat and Terminal. (#1815)
- Mesa lets the active agent choose a model for delegated work within your project settings. Claude Code can now use its own default for Explore tasks when no model is specified. (#1816)
- Smarter decisions now uses Jev 1.16.0, TypeSafe's long-term support release. If you turned off experimental decisions, ask for source suggestions on demand. (#1823)
- In Mesa Phone Chat, tap the session title to jump between prompts and replies, preview recorded edits in place, and open Files or Git beside your draft. With an updated Mac, Find can also search the full conversation. (#1829)
- The phone app's Agents list shows a coordinator and its workers as one block, with each worker's state and what a waiting one asks, and a coordinator's session opens its crew from a line under its title. Every row names its agent, projects are picked from one list, and the app's lists sit on cards. (#1798)
- The Agents list on your phone updates sooner when a worker needs your attention. (#1817)
- Mesa on your phone remembers the last verified address for each Mac and reconnects sooner when you switch networks. Long conversations update with less work on the Mac. (#1818)
- In Mesa Phone's Work tab, search projects from a single picker and find tickets, pull requests or automations by typing. See owners, live sessions and recent runs right in the list. (#1828)
- Preview context in Session details now shows the matching passage, its date and why it matched. Select the citation to read the line in context. Automatic advice skips notes that share fewer than two content words with your prompt. (#1820)

### Fixed

- Mesa no longer tells a Slack thread that a bot wrote no answer while the bot is still posting its reply. (#1797)
- Usage now counts Gemini replies in Antigravity and includes GPT-6.3 Astra in cost estimates. Mesa checks for new models and price changes daily and applies them to past sessions too. (#1827)
- Vault capture now uses the session's agent for both automatic and manual captures, even when the project defaults to another agent. (#1834)

## 1.5.0 - 2026-12-27

### Added

- Chat keeps drafts and attachments between sessions and lets you edit or cancel queued prompts. You can copy, quote and pin messages, see reply details and start a new session from a supported turn. (#1776)
- Use Cmd+F to find earlier messages in Chat, jump between prompts in the margin and pick up where you left off. Chat settings let you change the reading width, text size and send shortcut, and replies now show diagrams and math inline. (#1775)
- In Chat, open a tool call to inspect its input, output and file changes. Follow the agent's thinking and checklist when available, and see when a command has gone quiet. (#1772)
- Cloud logs follows your Mesa default agent. Use the menu beside Query library to choose Claude Code, Codex or Antigravity for questions, summaries, query drafts and fixes without changing your default. (#1792)
- Session agent icons: session cards, worker rows, archived sessions, project session lists, the session header, and the session switcher now show a subtle Claude, Codex, or Antigravity icon so you can tell which agent each session runs at a glance. (#1758)

### Changed

- Automations now shows each rule beside its run history. Use Needs you to find approvals, failures and held runs, then open a bot's schedule or resume it from the same screen. (#1770)
- Chat previews prompts and replies in the turn minimap. Expand a pinned prompt without leaving your place, inspect token usage under a reply, and keep your table width and streaming preferences across chats. (#1787)
- Cloud logs now has two tabs above the shared filters. Open Error Reporting for grouped failures or Logs Explorer for individual entries. The Query library keeps saved views and recent Asks together. (#1774)
- Joining a Company library with signed approvals and taking new versions are faster, especially when several versions arrive together. (#1777)
- Error Reporting shows the first and last time each error appeared alongside its event count. View in Logs Explorer opens the matching entries directly from the error heading. (#1781)
- Ask Claude about an error and read the answer in Error Reporting. When you open its entries in Logs Explorer, Back to error returns to the same group and filters. (#1783)
- Cloud logs spells out Environment in setup and filters. Logs Explorer explains when a question goes to Claude and how to search for the same words literally. (#1786)
- Logs Explorer labels the timeline, fields and results and shows the number of errors in the chart. Select one or more entries and choose Explain selection to draft a question in the search field. (#1782)
- Cloud logs now offers Google Cloud sign-in during project selection and distinguishes missing access from a signed-out account. Empty results suggest which filters to change. (#1784)
- Logs Explorer now lets you search by text, set a minimum severity or ask Claude a question in one place. Open Show query for the exact filter, or use the Query library to run a recent or suggested query. (#1779)
- PR reviews now ask for the project's review skill using the selected agent's syntax. If the skill is absent, Mesa asks for native review. The agent is asked to report an incomplete review before leaving any comments. (#1795)
- Explore Mesa with new screenshots, search the guides and CLI commands at mesaai.dev/docs, and read the notes for each release at mesaai.dev/changelog. (#1794)

### Fixed

- Automatic session naming now asks the session's own agent (Claude Code, Codex or Antigravity CLI) using a fast low-cost configuration, and falls back to another allowed agent when that one is not installed or fails. (#1761)
- Company library history now keeps the links and confirmed approvals for the pull requests Bitbucket returned and lists any it could not read. (#1780)
- Chat keeps your agent's permission mode, model and effort when you switch views, wake or resume a session. If Codex asks a question while an approval is waiting, answering it brings the approval back. (#1773)
- Child sessions and workers now use the parent's coding agent by default. The New worker dialog shows its models. Explicit agent choices and bot settings still take priority. (#1771)
- The Session Board now follows renames in Codex. A name you set in Mesa still takes priority. (#1762)
- Messages and child reports no longer type into your agent's Terminal or submit your draft. Supported Codex Terminals can receive messages while idle. Update Mesa's hooks for mid-turn delivery. Session actions shows messages waiting for a turn or needing a delivery check. (#1785)
- Mesa skips GitHub pull request lookups when you open session details or check session states in the ticket list. Overlapping Session Board refreshes share one lookup. (#1791)
- Switching to Chat works right after starting an Antigravity or Codex session, before sending the first message, and switching back to Terminal works before any message is sent too. (#1759)

## 1.4.2 - 2026-12-26

### Added

- Git icon count: the Git icon beside a session shows how many files changed, or a dot when everything is committed but the branch is ahead. (#1744)
- A Session column in Reviews: each pull request names the bot or session that reviews it, left findings on it or, for your own, works on its branch, with what it does now, and a click opens it. A bot's review is said by the bot's name. (#1743)

### Changed

- Logs is in the sidebar under Automations, one click away, where it was in the More menu before. (#1744)
- One design for every dialog, setup, settings page and notice: a setup shows its parts under each other, buttons keep one order and one set of words, and anything that could not be read says why, with Try again. (#1746)
- One spinner, one look for a refused field or action, and four dialog widths across the app. (#1750)
- Setups stay open: Escape and a click outside no longer close one, and a dialog asks before it drops what you typed. Stop sharing, Unpair and Disconnect ask first too. (#1746)

### Fixed

- What a bot works on itself shows under In progress on its Home, where it stayed under Planned until it was closed. (#1741)
- A bot can start a review: when an automation asks it to, it opens the same review session as Start review does, and is told when the review is done. (#1741)
- A menu opened right as a dialog closes stays open. (#1752)

## 1.3.0 - 2026-12-26

### Changed

- Clearer colours in light and dark: the sidebar, the side panes, cards and menus each have their own shade, text and state colours are easier to read, and what is picked no longer looks like what the pointer is on. Groups of buttons and the Tasks filters look like controls, and a session's agent menu shows each agent's logo. (#1733)
- A file's Changes view looks like All changes: no empty strip on the left, quieter colours that run under the line numbers, and room between the plus or minus and the code. The file editor's line numbers take less room too. (#1734)
- Clearer colours in Reviews: the comment you are on stands out from the one under the pointer, and the keyboard's focus is easier to see. (#1736)
- Reviews and a pull request open at once with what Mesa last read, and refresh in place several times faster, as Mesa asks GitHub and Bitbucket about your projects side by side. (#1734)
- Search fields, small icon buttons and pickers look the same across the app, and an icon button names itself under the pointer. (#1735)

### Fixed

- Copy log path, after a project check fails, copies the path in the Mac app. (#1735)

## 1.2.0 - 2026-12-25

### Added

- A machine at Amazon or Microsoft in the same three steps as at Google: sign in, choose a name and a place, and press Create. Only your Mac's address can reach it, it costs money until you delete it, and Settings, Machines deletes it with its disk. This is new, and has not been tried on real Amazon and Microsoft accounts yet: after a delete, look there that the machine is gone. The guides for AWS, Azure and Hetzner are gone; a server you made yourself still connects by its address. (#1684)
- Files open in a code editor with tabs, on the project page and beside a session. It has line numbers, colours for the usual languages, find and replace, Vim keys, and a Changes view against the last commit. It saves by itself, and stops to ask when the agent changed the file first. A path in a chat, a terminal or a diff opens beside the session, at its line. Settings > Files has a switch to open files in VS Code, Cursor, Zed or another editor instead, and `mesa files open` follows it. (#1650)
- The Files tab shows each file's git status and follows the disk by itself. Right-click a file or folder to stage, discard, rename, delete to the Trash, copy, reveal in Finder or search in it; filter by name; and drop files from Finder to copy them in. Images open in the tab, with zoom and an SVG's source one click away, and other files show what they are and open in their app. (#1647)
- PDFs, sounds, films, CSV and TSV tables, Mermaid diagrams and Jupyter notebooks open as themselves in Files and beside a session: zoom about the cursor, sort and filter a table without changing the file, and switch to the source from the header. Mermaid blocks in Markdown are drawn as diagrams too. (#1683)
- Find anything in your files: Cmd+P opens a file from a few letters of its name, and Search (Cmd+Shift+F) finds text in every file of a project or a session's worktree, with match case, whole word and regular expressions; `mesa files find` and `mesa files search` do the same in a terminal. (#1676)
- Find in a session's terminal with Cmd+F, through all it has shown. A printed path or web address opens with a Cmd+click or offers a menu on a click, and a right-click copies the last output. (#1676)
- Git and Checks beside a session: stage, commit and open a pull request on GitHub or Bitbucket without leaving it, then see its checks with their logs and every comment. Queue sends a comment to the session's agent, and a failing check has Ask the agent to fix it. (#1680)
- One diff of every change, in the session's All changes tab and the project's Git tab: a file tree, coloured code with the changed words marked, F7 to the next change, files marked Viewed that stay folded, image compare, and any branch or commit to compare with. The Git tab's History searches messages, authors and paths, and checks out, cherry-picks or reverts a commit. The editor names who last changed the line you are on, and a file's menu has its history. (#1678)
- A machine at Google in three steps: sign in to Google, choose a name and a place, and press Create, and Mesa makes the machine with its network closed, connects it and installs itself. It costs money at Google until you delete it, and Settings, Machines deletes it with its disk and reads at Google that both are gone. `mesa machines create google` does the same. (#1679)
- Connect your code: after a copy, or from Settings, Machines, sign a machine in to GitHub or Bitbucket from your Mac's browser. Git then pulls and pushes in every terminal there, pull requests work, and each project that git cannot reach is named with why. (#1677)
- With two GitHub accounts on a machine, gh typed in a project's folder, by you or an agent, uses the account of that project. (#1688)
- Connect a machine from one field: type `user@address` in Add machine, or run `mesa machines connect`, say yes to its fingerprint and give your password once. Mesa makes a key for that machine alone, installs itself there after your yes, and leaves your SSH config as it is. (#1667)
- A machine can be signed in to more than one GitHub account. Each project uses the account that can read it, for git and for Mesa's pull requests, and you can change it in Settings, Machines. Project addresses that use a name from your Mac's SSH config work there too. (#1682)
- Markdown files open rendered, with coloured code, images, an outline and find, and one key changes to the source or the changes; chats and vault notes show the same. An HTML file opens as its page beside the session with Open preview, sandboxed: it loads only the files in its folder and asks before anything else. The preview needs macOS 14 or later. (#1675)
- A pinned project has a pin beside its name in the sidebar, so you can see which ones stay on top. (#1642)
- One picker for projects, agents and models: search it, see what you picked lately first, and choose with the arrow keys and Enter. The start screen now lets you choose the agent and model of a session too, and your default is shown by its real name. (#1630)
- Tasks lists your open tickets from Jira, GitHub, ClickUp and Linear in one place, as a list or a board: narrow it to a project, a team's board, a sprint or a saved view, group it by status, assignee, sprint or epic, and see which tickets have a session. Click a ticket to read it beside the list and start a session from it. Drag a card on the board to change its status, or pick one in the open ticket, and comment on it there; `mesa tickets move` and `mesa tickets comment` do the same. Ticket lists now put what is to do first. (#1633)
- An open ticket in Tasks has an Activity tab, and `mesa tickets activity` prints the same: who changed its status, assignee, priority, labels, sprint or title, and when, with the pull requests linked to it, from Jira, GitHub and Linear, and how long it was in each status from ClickUp. Statuses that trackers write differently, such as Jira's To Do and Linear's Todo, are now one group in the list and one column on the board, and the ticket slides out when it closes. (#1639)
- `mesa tickets` with no project lists the open tickets of Jira, GitHub, ClickUp and Linear together, with each one's scope, sprint, epic and sessions. `mesa tickets scopes` lists what to narrow it to, down to one team's sprint, a Linear project or a ClickUp List. (#1631)
- Your sessions and bots can merge a pull request and resolve its threads on GitHub and Bitbucket, with `mesa prs merge` and `mesa prs resolve` and the same checks as you. A review session and an advisor still cannot, and only you finish a review. (#1727)
- Cancel a question to Claude while it runs: its agent stops and your question stays in the field. The summary written from your comments now follows your review voice, and a finding names the agent that wrote it, also after the project changes its agent. (#1712)
- Review a pull request without leaving Mesa: a plus on each line writes a draft comment, for one line or several, threads take a reply, and Finish review sends your drafts with a comment, an approval or a request for changes. What you are writing is kept until it is saved. (#1709)
- Decide on what the agent found: each finding shows on its line with how sure the agent is, to keep as your comment, edit or discard, and new ones appear while it still reviews. Ask Claude, beside Comment, answers a question about the lines you picked for you alone, and Finish review can write its summary from your comments. (#1710)
- Finish a review from the terminal: `mesa prs finish` sends your drafts with a comment, an approval or a request for changes. What an agent wrote is a finding that stays unsent until you keep it with `mesa prs keep`. (#1706)
- Merge and resolve work on Bitbucket too: Merge goes in the way the repository does by default, is offered only when you may merge, and says first what still holds the pull request back. When the branch moves while you read, Finish review sends nothing and shows you what is new. (#1719)
- Pull request comments in the terminal: `mesa prs show --json` gives everyone's threads in full, `mesa prs draft` takes several lines (`--from`) and removed ones (`--side old`), and `mesa prs edit-draft` changes a draft you have not sent. (#1704)
- Whose turn on a pull request: `mesa prs` says why each one is there, and with `--json` its comments, checks, reviewers, size and conflicts. `mesa prs --done` also lists the ones you approved or left drafts on, and the ones you reviewed that closed in the last 7 days. (#1703)
- New since your review: when the author pushes after your review, the files they changed are marked New, and one choice shows only what they changed since then, without what came from the base branch, with how many commits they pushed. (#1708)
- Reviews your way in each project: Start review can leave drafts for you or post the comments directly, and Do this every time in this project keeps your pick, so the button does it from then on. (#1702)
- Your own pull requests in Reviews: the new Yours tab lists the open ones you or your agents opened in your name, each with where it stands. With one project picked, an Everyone tab takes the place of the All open PRs switch. (#1728)

### Changed

- Codex and Antigravity chats: each step shows once, in order, with the command it ran, and you can attach images, answer their questions, pick the efforts each model takes and see both agents' plan limits. Claude Code's plan now shows in full in the card that asks to start on it. (#1636)
- Ages on screen, such as "5m ago" or "expires in 2 days", now move on by themselves while a screen stays open. (#1657)
- The Tasks board grouped by status always shows To Do, In Progress and Done, so you can drop a card on one that is empty. (#1642)
- Signing a machine in to Bitbucket takes one step: your email and one token, for git and pull requests. The sign-in to Atlassian is optional, and adds Jira, Confluence and the twg command. (#1682)
- The page for a Bitbucket token opens with Bitbucket and the permissions Mesa needs chosen, where Atlassian allows it. Mesa also says when a token was made without permissions. (#1688)
- Bring your work to a machine: after connecting, one page signs in to your agents and copies all your projects, sessions, bots, Automations, settings and notes in one press, or those you choose, and asks before a file that may hold keys goes. The setup in four parts is gone, and the copy of the machine's notes and the undo are in Settings > Machines. (#1667)
- While Mesa makes or deletes a machine at a cloud, it says what the cloud is doing now. The list from your SSH config no longer offers GitHub and other code hosts as machines. (#1688)
- Connect your code is shorter: sign in to GitHub or Bitbucket, and Mesa gives each project the account that can read it. Your name and email for commits come from this Mac, a project is named only when no account can read it, and the account of a project is changed in Settings, Machines. (#1688)
- The copy to a machine shows each step as it happens, from your notes to the comparison of every file, and says "Everything arrived" at the end. It goes on when you close the window, and Mesa says where to find it. (#1688)
- The first session on a new machine starts on its work: Mesa asks once whether agents may run in your projects' folders and opens an agent's own terms during the sign-in. New sessions there use an agent that is signed in, and one that waits on such a page says that it needs you. (#1688)
- The machine window no longer closes by a slip: Escape and a click outside do nothing while you sign in or fill something in, and the X asks first. Coming back opens the step that is not finished. (#1688)
- The Replies panel and its Command Shift R are gone from the pane beside a session. Chat shows every reply with Copy on each code block, the Diff's notes send feedback on changes, and hovering a terminal still offers Copy for the latest reply. (#1646)
- The file lists in a project's Files and Git tabs and in a commit's changes can be dragged wider or narrower, and each keeps its width. Reviews opened from a project stays on it when you leave a pull request and come back, and following a view of another tracker says what to click. (#1640)
- A project's page has five parts, Overview, Context, Git, Files and Settings: Overview lists its worktrees with Review worktrees and automatic cleanup for that project alone, and Settings holds its skills, instructions and automations. Its Reviews, Vault and Automations open narrowed to it from the page or its menu, its tickets are in Tasks, the Impact tab is gone, and the lists in Reviews, Logs, Vault and skills can be resized. (#1634)
- A project's + in the sidebar opens a small menu: New session starts at once in its own worktree, New terminal opens a terminal in the project, and New session with options opens the dialog. (#1642)
- The sidebar keeps Search, Tasks, Reviews and Automations in place while your bots and projects scroll, with Vault, Map, Daily, Logs, Doctor and Shortcuts under More, and the Grid in Search. Collapsed, it is a narrow rail with your bots and the five projects that need you most. The sidebar's tabs are gone, and with them their settings and the `mesa sidebar tabs` command. (#1632)
- Start session on a ticket, and New session with options in the menu of a project's + in the sidebar, open one small dialog: pick the project (it remembers the last one used for that Jira project, repo, Space or team), the agent, and whether to use a worktree, include the ticket and move it to In progress, then press Enter. New terminal session is now in the project's ... menu, and in Edit bot a model can go back to the agent's setting. (#1638)
- Refreshing usage writes only the current month and no longer every reading since you started, so your Mac's disk has much less to do. The numbers stay the same, and what you have is taken over by itself. (#1644)
- A pull request opens on a full review screen: its files as a searchable folder tree, the diff with every comment on its line, and a column with all comments or what the pull request is about. N and P step through the comments, T searches the files, and any file opens whole, read only, as it is in the pull request. (#1707)
- Reviewing in Mesa is simpler: a pull request opens on all its changes with the new ones marked, says what you last answered, has comment cards that are easier to read, and comes back as you left it. Its checks and pipelines, with the log of what fails, are in a Checks tab beside the changes. (#1719)
- The Reviews list asks Bitbucket only for the pull requests that changed, so it opens faster and no longer runs into Bitbucket's limit; when Bitbucket still asks Mesa to wait, the list stays as it was and says so. An empty list now says "Nothing to review" in one place. (#1724)
- Reviews is a queue that says what to do next: your turn, ready to merge, waiting on others and done this week, each pull request with why it is there, its comments, checks, reviewers and size, and one button for the next step. Filter it by title, person or number, and move with J, K and Enter. (#1705)
- Text fields no longer correct or capitalize what you type, and switches show the picked choice more clearly. (#1719)

### Fixed

- While a machine is away, Restore all and the bot suggestions in the sidebar are off, like the other actions. (#1644)
- mesa company names the real next step once its file is made. (#1644)
- Settings > Organization names every setting your company manages, and its value, in plain words. (#1644)
- A tool that is slow to answer no longer stops the whole Doctor report: it gets more time, and is one line when it still says nothing. (#1688)
- Files and Git beside a session: a long diff scrolls smoothly and keeps its room beside the logs, a terminal's last rows are no longer cut, an open image is drawn again when it changes, and an HTML preview loads again when a stylesheet or image its page names does. Blame follows each commit, and leaves new files alone. (#1685)
- On a machine that is signed in to Bitbucket or GitHub, git also works for a project whose address uses one of the host's other SSH names, such as ssh.bitbucket.org. (#1682)
- Moving to a machine brings git projects over whole: submodules that were never initialised, and branches and tags whose names end in ".sample". Mesa now says before the copy that all of the git history goes, and git aliases that may hold a password stay and are named. (#1644)
- A menu longer than the window, such as a project's ... menu in the sidebar, now scrolls, so you can reach every action in it. (#1642)
- Moving projects says what to do with a session that has not ended, also when its terminal is gone. (#1644)
- Quit Mesa, by the menu or Command Q, asks about files that are not saved instead of losing them. Beside a session, the row of icons marks only the panel you see, a file picked in Git opens on its changes, and a file tab's menu can reveal the file in Finder or open it in its default app. (#1689)
- A session you just started or restored says that it is loading until Mesa has it, and no longer that it is unavailable. (#1644)
- The sidebar keeps sessions under their projects while your company's file cannot be used. (#1644)
- Messages in the app about a needed sign-in or missing hooks no longer name a command: the sign-in one goes away once you signed in, and the one at a shared session has a button that installs the hooks. (#1644)
- Pull requests on Bitbucket open and list also when Bitbucket leaves something out: a large file whose lines it does not count shows without counts, one pull request that cannot be read no longer hides the others of its project, on GitHub too, and a log that is no longer kept says so with a link to its page. (#1721)

## 1.1.0 - 2026-12-24

### Added

- Antigravity works wherever Claude Code and Codex do, once `agy` is installed: open its sessions as Chat, with permission cards and pickers for model, effort and mode, start workers on it, and run a bot on it (in every mode but Read only, which it has none for). Update hooks once so Mesa sees when its turns end. (#1548)
- Audit log: `mesa audit export --to <folder>` writes what was done in a profile as one line each, without prompts, replies or keys, and a company can have it sent each hour from the work profiles it names. (#1537)
- Read only, a new permission mode for bots: the bot reads your projects and answers, in Slack too, without ever stopping for your permission, and anything that would change something is refused. Pick it in Edit bot, or with `mesa bots set <name> permissionMode read --widen` and then `mesa bots fresh <name>`. (#1549)
- Company bots: New bot lists the bots your company shares in its library, and you install the ones you want, with every rule switched off. When the company improves one, its words change by themselves, what you changed stays yours, and anything that makes it run or cost more waits for your yes in the bot's Needs you. Propose in a bot's menu sends yours to the others, with only what you pick. `mesa library bots` does the same in a terminal. (#1555)
- A switch for naming sessions: Settings > Sessions > Names says that a session's first messages go to Anthropic for its name, and turns that off; `mesa config set sessions.autoName false` does the same, and a company can decide it. The guide for a company now says in plain words that the file for your Macs holds the password to everything your people share, and moving projects to a work profile says how older activity can be sent later. (#1590)
- Set up Mesa for a company: a guide in Settings > Organization asks whoever looks after Mesa one question at a time, about the rules for agents, shared skills, shared sessions, the work sign-in and the record of the work. It tries each answer, then writes the file for your Macs and the messages to send. A repository that has skills already can become the shared library, the library can move between GitHub and Bitbucket with its history, and people on GitHub get access from Mesa. Each person sees one page with what their company set and what it can see. (#1567)
- Company library: share Skills with your company in a private GitHub or Bitbucket repository. Start one or open an invitation in Settings, Company library, and what is merged there is in all your projects by itself, checked on your Mac before it is used. In a project's Skills tab you can change one, try it on your Mac, and propose it as a pull request. `mesa library` does the same in a terminal. A company that manages its Macs can name the library in its settings for Mesa, so people are in it without an invitation, or turn it off. (#1530)
- Company notes: searching the vault also finds the notes your company shares in its library, marked with its name, and your agents find them the same way. Propose sends one of your notes to the others, and Change suggests a better text for one of theirs, after you have read every line that leaves your Mac. Your own vault stays as it is. (#1564)
- Shares for your company alone: on a Mac with your company's key, a shared session opens only in Mesa on a Mac your company manages, not in a browser, and the Share window says who can open it. A company can allow no other kind of share. (#1547)
- A company can run Mesa's server in its own Cloudflare account, with its own limits for shared sessions, and the setup guide's new step "Whose server should Mesa use?" checks it before it keeps its address. Phone notifications do not arrive with a server of your own yet; docs/broker.md says how to set one up and what Cloudflare may bill you. (#1588)
- Settings shows what a company decides on this Mac: each setting it locks says so and by whom, Settings > Organization lists them all with the state of the activity record, and a bar tells you when the company's settings cannot be used. `mesa audit verify <folder>` checks a collected audit log, which can now also go to Splunk, Datadog or a bucket. (#1543)
- Company sign-in: a company can ask people to sign in with its own Google, Microsoft or other identity provider before they start or send anything in Mesa, through the settings its device management delivers. Running sessions keep running, a sign-in holds for 72 hours offline, and it stays in your Keychain. Microsoft and other providers are untested with a real account. (#1551)
- Set up a machine from Mesa: Add machine now guides you through making one at Google Cloud, AWS, Azure or Hetzner, or connecting your own, then shows what is left to set up, signs in to each agent from your browser, and keeps a copy of the machine's vault on your Mac to read. (#1611)
- Managed config for companies: a configuration profile from your device management can lock Mesa's settings on every Mac, choose which agents run and with which permissions, and turn off what Mesa sends, from updates and sharing to Slack, bots and Cloud Logs. `mesa config` says what is locked, and `mesa doctor --json` where everything Mesa sends goes. (#1531)
- Mesa runs on Linux: install the `mesa` command on an x86-64 or arm64 machine with Ubuntu 22.04 or newer by the release's install script, and sessions, bots, automations, Slack and the phone go on there day and night, also after a restart once the scheduler is installed. `mesa doctor` says what the machine still needs, and `mesa update install` updates it. (#1606)
- Move projects in the app: choose projects in the profile menu, in Settings or on a project, see what goes and what stays, copy them to another profile, and then keep both or remove the originals. (#1565)
- Move projects to another profile: `mesa profile move` copies chosen projects with their notes, Receipts, ended sessions, usage, prompts, Automations and bots, first shows what goes, what stays and what needs your decision, and removes the original only when you say so. The other profile can get a new vault, and you can copy your whole vault into it. (#1556)
- Move this Mac to a machine: Mesa copies your projects, ended sessions with their chats, bots, Automations, settings and vault to a machine of yours, checks the copy and leaves everything on the Mac as it was. When you say so, you go on there and the bots and Automations pause on the Mac. (#1614)
- Your own bucket for shares, step by step: pick AWS, Google Cloud, Cloudflare R2 or Backblaze B2 in Settings > Sharing, and Mesa fills in the values, gives you one command or a few short pages to follow, and checks that the bucket works and is private. Everything can be changed, and `mesa share store guide` does the same in a terminal. (#1532)
- Share a session by link: `mesa share <session>` seals a redacted copy on your Mac and gives a link that expires, and New session, From a share link (or `mesa open --from-share`) starts a session that reads a colleague's shared one, asks before it acts, and can take its changes into a new worktree. With `--out` it goes in a file instead. (#1508)
- Share from the app: Share in a session's menu shows what leaves your Mac and gives a link that opens in the browser and in Mesa, where a session continues in your own copy of its project, with the shared conversation in view, and sends nothing until you type. Shares can also go to a bucket of your own (S3-compatible or Google Cloud Storage), set in Settings > Sharing. (#1511)
- Machines: use Mesa on another computer from this Mac over SSH. Add it in Settings > Machines or with `mesa machines add`, then switch to it from the profile button to see its sessions, terminals and chats, which go on while your Mac sleeps. Its notifications show on the Mac while the window shows it. (#1609)
- Tidy up in the Vault screen, and `mesa vault tidy`: Mesa finds notes that a newer decision replaced or a newer note repeats, and you pick which ones move to the archive. Nothing is deleted, and you can undo a move. (#1576)

### Changed

- Mesa's own service is at broker.mesaai.dev: sign-ins to your sources, shared sessions, new phone pairings and feedback go there. Sources, phones and shares you already have keep working, with nothing to do. (#1563)
- Agents follow Mesa's own skills more reliably: they save project decisions to the vault with the right command, and keep handoff notes out of the shared temp folder. (#1540)
- Setting Mesa up for a company takes the whole window and can be continued from Settings > Organization, and what a company sets and sees is said in fewer words. In the whole app, what you can click shows the hand cursor, only the picked choice looks picked, and lists no longer cut letters off. (#1595)
- Done reports arrive together: when a worker finishes while others of the same session still work, its report waits up to 2 minutes for theirs, so the parent session wakes once instead of once per worker. Questions and failed or blocked reports still arrive at once, and the Crew panel says when a report waits. (#1574)
- Move projects tells its last choices apart, and says what a partly undone copy left behind and why. A share link that opens only in Mesa says so beside it. (#1595)
- Session actions: the menu at the right of a session's bar is one plain list of what you can do with it now, and says why when something is blocked. Send a message opens its own box, and the session's decisions and vault changes moved to its details. (#1513)
- A session's header is shorter: the side pane's button is now beside the Session actions menu, and the Archive button is gone from there. Archive a session from its row in the sidebar. (#1620)
- Set up Mesa and a machine's setup are now four short parts, one open at a time. On a machine, one press makes the vault, brings sessions back after a restart and copies the notes to your Mac; on your Mac, you can select all your projects and bring in their past conversations. (#1613)
- Mesa's website and share links are at mesaai.dev. Links you sent with the address from before still open, in a browser and in Mesa, and a bucket you set up for shares needs no change. (#1559)
- Vault search finds what is current: it lists the 10 best notes and leaves out receipts, the log, the archive and weak matches, with Include everything to see them all. A new decision can also replace an earlier one, which stays readable, links to the new one, and no longer shows up in searches or project context. A project's context now lists the newest lines of the index, where it listed the oldest. (#1575)

### Fixed

- The model picker in New bot, Edit bot and New worker lists the models Claude Code and Codex offer now, Opus 5.6 and Sonnet 5.6 included, and keeps up with new ones by itself. Pick the agent, then a model: each family is one line with what it is for and its context size, and Default says which model it is. New worker offers the models of the agent the worker will run on, and a session on Haiku 5.5 measures its context against 1M. (#1541)
- A bot that asks first answers questions about your registered projects, their git history, your sessions and your usage without a permission prompt for each read, and still asks before it changes a file, runs a program or goes online. A bot you have already picks this up with `mesa bots fresh <name>`. (#1545)
- A Claude Code session now keeps its permission mode when it moves between Terminal and Chat, a message sent while the agent works no longer shows a second time at the end of the chat, and Open in Obsidian on a machine opens this Mac's copy of the note. (#1615)
- News from child sessions no longer shows as "Stop hook reported a problem" in Claude Code or "Blocked by hook" in Codex. It also waits while the parent session has a question open for you, for up to 15 minutes, so the question stays in view. (#1533)
- When your company turned bots off, Mesa no longer offers one or the scheduler for it, and says so in one line. The company's first page goes on when the folder for the work notes is there already and empty or Mesa's own, and otherwise says what is in the way. (#1625)
- Company library and setup: ending someone's access also ends their open invitation, and Mesa says so when it cannot tell whether one is still open. Accounts with an underscore in their GitHub name can be invited to a signed library, an old commit with an unusual name no longer stops anyone from joining, a new team in the company setup starts with nothing looked over or sent, and connecting your own bucket again keeps its folder and place. (#1593)
- A company library at Bitbucket shows who approved each version, and where Mesa cannot confirm an approval it says only that. Mesa now says what Bitbucket needs before you start, and what is missing on this Mac. (#1597)
- People can be let into a company library in a personal GitHub account, and Mesa says first that they can change it too. Leaving a library removes its skills from every project at once, and having no access is said in plain words. (#1595)
- The context ring in a session's header keeps its reading while the agent works, instead of often going back to "No context reading yet". (#1510)
- Mesa keeps answering while its window is hidden: macOS used to pause it after about four minutes, so notifications and the Board waited until you came back (macOS 14 or newer). (#1609)
- The anonymous install count works again: version 1.0.0 stopped sending it, and turning it off there did not erase your install. If you turned it off it stays off; if you did that in 1.0.0, run `mesa installs off` once more, or switch it on and off in Settings > General, to erase it. (#1520)
- Mesa no longer slows the Mac down with hundreds of waiting processes when many sessions work at once: a list that is read again and again has one read running and one waiting, one that hangs is stopped, and reading the bots takes no lock and writes nothing. A busy Mac no longer shows "a session record does not read" for records that are fine, and a failure that passes by itself is not told. (#1621)
- The guide for a Google Cloud machine now asks how long the machine may run before it shows the command that makes it, and opens again where you left it. A command that Mesa runs for the app or for a machine no longer hangs now and then on a Mac while it waits for its input. A machine no longer collects old Mesa processes after lost connections, usage shows after a sign-in in a terminal, and Doctor no longer warns about hooks of an agent you do not have. (#1618)
- When a machine is another one than your Mac was copied to, under the same name, Mesa starts no bot or Automation there by itself: it says which ones the first machine may still run. Going over to it is refused until you copy again, and what you took away on a machine is not put back. (#1619)
- Setting up a machine: a project you clone in its setup shows in the sidebar at once, and an agent's plan limits are read as soon as it signs in. A past conversation you import stays closed until you open it: Mesa no longer starts every one of them at the next launch. (#1613)
- A Claude Code session you stop comes back in the mode it was in, also when it had just been changed on its screen. A session you open again while it is still falling asleep now wakes, where it could stay stuck asleep. `mesa automations list` names the bot a rule asks. (#1622)
- The phone's connection ends on time when your company turns the phone off: on a busy Mac it could stay open several seconds longer than it should. (#1560)
- When Mesa opens your sessions again after a restart, the main pane goes on with the session that came back, and no longer stays on the ended one with an empty terminal. (#1614)
- `mesa share remove` and `mesa share link` take a share whose id starts with a dash. (#1547)
- The status bar's usage figure shows Claude's and Codex's 5-hour limit, the one that runs out first, and turns to 100% when the weekly limit is used up. A weekly limit for one model and extra usage no longer change it. (#1512)
- Mesa works with tmux 3.8: after one session's program exited, the Session Board, stopping a session and switching a Chat to the terminal could fail until its window closed. (#1554)

## 1.0.0 - 2026-12-16

### Added

- Advisor: give a bot, a project or a new session an Advisor bot, and it answers their questions and checks their plans and pull requests before you. What only you can decide waits in its Needs you, and its Home lists what it decided and why, so you can correct it. An Advisor advises its project from the moment it is made, and its Advises setting (in Edit bot, New bot or `mesa bots set <name> advises`) can make it advise chosen projects or all of them; a project's own advisor still comes first, and project Settings says where its advisor comes from. (#1483)
- Pull request automations: a rule can start when a pull request in its project opens, a check fails, or it gets a review or a comment, on GitHub or Bitbucket Cloud. The rule dialog now has two panes, with the trigger in a sidebar. (#1435)
- An automation started by a pull request or a ticket now knows which one: a pull request run gets the event's link, check or author (quoting only trusted authors, as data), and opens on the pull request's branch or tells the session already on it; a ticket run starts as `mesa open --from` does. (#1438)
- Ticket automations: a rule can start when a new ticket appears in one of its project's followed ticket views (Jira, GitHub Issues, ClickUp or Linear). The rule dialog offers "New ticket" with a view picker. (#1437)
- Ask a bot where the work is: label a ticket `bot:scout`, or start a comment with `@mesa scout` on a ticket or a pull request, and it gets the ask in its chat and answers there. The Connectors tab of its panel lists every place it can be asked (GitHub, Jira, Linear, ClickUp, Bitbucket and Slack) with a button to connect each, and you choose who else may ask it. (#1480)
- Bots keep a numbered list of their work, from the command line: `mesa bots items scout` shows what needs you, what is in progress, planned and closed, each item with what done means, its workers, its links and everything that happened to it. A bot can also mark the option it would pick when it asks you to decide. (#1475)
- A bot's panel: open a bot's chat and its panel is beside it, with what needs you to answer in place, its work, goals, chats and dashboard, and what it spent this week. Open an item to see everything that happened to it, pause several bots at once, and type @ in the composer to ask a bot or name a file. (#1477)
- Bots have goals: give one a standing goal with milestones it measures (`mesa bots goals`, `mesa bots milestones`), and a new bot's first chat asks you for them. A bot now proposes changes to its own setup, which you apply, decline or undo (`mesa bots proposals`), and you can share one as a file with `mesa bots export` and `mesa bots import`. (#1476)
- Bots in the app: the Sessions tab has a Bots group above Projects, where each bot has its own pixel animal, says what it is doing, and opens its chat and its workers. New bot needs only a goal, and Edit bot changes its animal, model, permission mode and limits in one dialog. (#1472)
- Bots tour: after the update, a short guide helps you make your first bot, ask it something, give it a morning routine, and connect Slack so you can ask it from anywhere. Take it again from Settings > General. (#1497)
- Bots work on their own: an automation can ask a bot in its Home chat on a schedule, a pull request event or a new ticket, and a Heartbeat or a daily, weekly or monthly check-in wakes it to work toward its goals. See what each bot costs and give it a weekly budget, pause it to hold what comes in until you resume it, or start its chat fresh with its memory kept. (#1471)
- Bots, from the command line: `mesa bots create scout --purpose "..."` makes a named agent that stays, with one chat you can come back to, a memory in your vault it keeps between sessions, and its own workers, model and permission mode. (#1467)
- Try Chat: if you keep opening sessions in Terminal, Mesa shows once what Chat adds, with a button to switch that session or to use Chat for every new one. (#1497)
- A coordinator can turn down its worker's permission prompt with a reason (`mesa reports deny`), and, with Settings > Sessions > Let coordinators allow their workers' permission prompts on, allow it once when the guardrail allows what it runs (`mesa reports allow`); you still see the prompt and the first answer wins, the worker's card says what its coordinator answered, and each allow stays in the Inbox to review. The mesa skill now says what a good task spec holds and how to recover a stalled, silent or failed worker. (#1452)
- Worker cards in a coordinator's chat: each `mesa worker` call shows as a card with a live row per worker it started (state, agent and model, diff counts, Open, Message and Stop), each delivery of Child reports shows as one card with a row per report and a reply field for a question, and a strip above the composer shows the crew's workers as chips, the ones that need you first. (#1450)
- Crew follow-ups and a lighter crew: Follow up on a done worker's card gives it more work as a new task, Retry here continues a failed task in the worktree its worker left, `mesa worker <project> --ready` starts every ready task in one command, and a worker that reported goes to sleep after 5 minutes (Settings, Sleep finished workers) and wakes when sent anything. (#1451)
- When a Claude Code or Codex turn ends saying the work is done, Mesa asks the Decision model whether that turn shows it, and when the model is sure it does not, the agent goes on once to run the check or say what is not verified. Impact counts these as "asked for proof". A turn that says the work is not done yet ("It isn't done yet") is no longer taken for a done claim. (#1280)
- Choose how sessions open: Settings > Sessions > Defaults now has "New sessions open in" and "Bots open in", each Terminal or Chat. Bots, and the sessions they start, use Chat unless you change it. (#1496)
- Edit an automation: click a rule in Automations to change its name, trigger, action or permission, or use `mesa automations edit`. (#1496)
- Office: a title bar button opens a top-down pixel office where every session is a character, one room per project. Characters walk to their desk and type or read while their session works, wave when they need you and stroll when idle; children sit with their parent, subagents show as small robots, and a session working in several projects visits the other rooms. (#1275)
- Plan limits at a glance: a status bar along the window's bottom edge shows each agent's logo and how much of its tightest Claude Code, Codex or Antigravity (Gemini) plan limit is used, with every window and its reset on hover and all agents in one popover on click. Usage shows each limit as a gauge, and the Inbox warns once when a limit reaches 80 percent (Settings > Notifications > Plan limit warning). (#1458)
- Ask a bot from Slack: mention your app with the bot's name and your question, and the bot answers in the thread, with the work done on your Mac. Connect Slack in six short steps on the bot's Connectors tab, choose who can ask, and get a notice when your Mac was away for more than a day and may have missed a mention. (#1492)
- Connect a Slack app of your own with `mesa slack connect`: Mesa keeps its two tokens in the Keychain, listens for mentions of the app in the background, and checks on your Mac who may ask. Anyone you have not allowed gets a private note, and you get a notice with an Allow button. (#1491)
- Starter bots: New bot lists templates such as CI failures, Pull request review and Ticket triage, and From my sessions lists the bots Mesa finds in the work you repeat, each with how many of your sessions ask for it. Nothing is made until you create it. An Advisor bot reads the pull requests of your other bots first and says which ones need you. A bot's proposal says what kind of change it asks for, names a goal by its text, and reads "No milestones" instead of None. (#1478)
- Plan limits: `mesa usage limits` shows how much of each Claude Code, Codex and Antigravity plan limit is used and when it resets, tightest first. A session that stops on a usage limit shows "Limit, resumes <time>" on its card, and with Continue after a limit resets on (Settings > Sessions), Mesa tells it "Continue." once the limit resets. (#1457)
- Plan limits polled and Codex reset credits: Mesa asks Claude Code, Codex and Antigravity for your plan limits itself while its window is in front, each with its own sign-in, so the status bar is fresh with no session open (Settings > Coding Agents > Poll usage turns it off), and a Codex row with a limit hit offers Use reset to spend an earned reset credit after a confirm. (#1460)
- Worktree cleanup: Cleanup on a project's Overview lists the finished worktrees (merged, no session, nothing uncommitted) with their sizes, removes the checked ones with their branches and says how much disk that freed; Pin and keep holds one back. Settings > Git & Worktrees can have Mesa do it by itself after 7, 14 or 30 days. (#1465)

### Changed

- Automations: each run says what started it, with a link to the pull request or ticket and the comment it answers, shows its time in plain words, opens the session it started, and follows its progress while you watch. (#1496)
- Bots: a bot and the sessions it starts open in Chat, and its chat is easier to read. Home is one quiet list with what needs you first, the Heartbeat, check-ins and automations have a Schedule tab, the scheduler that bots need is one clear step with an Install button, and the sidebar shows which bots need you, with an arrow on each that opens its sessions. A new bot made from scratch keeps its goal, a Codex worker's report reaches its bot, and a message to a paused bot shows that it waits. (#1488)
- Every dropdown opens Mesa's own menu instead of the system's, with folders beside projects and, in New bot, models grouped under their agent's logo. A new bot keeps one animal while you type its name and goal. (#1496)
- The mesa CLI inside Mesa.app is now one native binary of a few MB instead of a Node executable of about 300 MB, so every mesa command, hook and status line starts faster. A command it cannot run says so plainly instead of falling back to another CLI. (#1277)
- A schedule is picked in plain words when you add or edit an automation: every few minutes or hours, every day, weekdays, weekends or every week at a time, with cron still there under Custom. (#1496)
- The reminder to install the scheduler in the sidebar can be closed. New bot, a bot's panel and Automations still ask for it, as bots cannot work by themselves without it. (#1497)
- Coordinators read less: `mesa worker` prints a short receipt ending with the next step, `mesa help --agent` prints an index with one command on request, `mesa tasks` in a session lists only your open tasks, and a worker's ended news after its own report or your stop waits for your next real news instead of waking you. Workers started from a script tool now get their cards in the chat too. (#1456)
- One side pane beside a session: Diff, Crew, Replies, Browser and Logs share one pane with a switch, one width and their own keys (Shift Command D, C, R, B and L), and each stays as you left it. Command J moves between the session and the pane. (#1472)
- Connecting Slack is easier to follow: one step a page, each saying what to click and opening the right Slack page, and you pick your name from a list where you had to find your member id. After some use, a dialog shows once what asking a bot from Slack adds, with a button to connect it. (#1497)
- New bot: a template now has the work it is for switched on, such as explaining each failed check, so the bot is useful from the start. If GitHub, Bitbucket or a ticket view is not connected yet, the warning has the button to connect it, and you can also make the bot first and connect later. A project that is only on your Mac gets a way to put it on GitHub. (#1497)
- Usage reads a long history in about a second with a fifth of the memory, and one half-written emoji in a session's log no longer hides the rest of it from Usage and Impact. (#1501)

### Fixed

- Bots no longer set each other off with comments. A bot ends each comment it writes with `(from a Mesa bot)`, which asks nobody, and after three asks of one bot on one ticket or pull request within 10 minutes the next ones wait for your yes. (#1482)
- Vault capture keeps what a long session decided at its start, and the design decisions it settles even when its pull request describes them, so a later session knows them from the vault without opening the pull request. (#1279)
- Chat's model and permission mode: a Claude session that has not answered yet shows the model, effort and mode it starts with, from Mesa or your Claude Code settings, instead of the words Model and Mode. (#1496)
- Chat for Claude Code sessions in Code Mode: choosing Chat on one now works and keeps it in Code Mode, its steps read as what each script did, and with a Claude Code older than 2.1.339 the chat opens beside the running terminal without a restart. Chat and Structured are no longer marked beta. (#1487)
- Codex sessions start again with Codex 0.177.4, which refused a setting Mesa passed to keep it off its background server; Mesa now uses Codex's own `--no-daemon`. (#1467)
- Codex sessions no longer stick at working or waiting: one reads working as soon as you allow its prompt, idle when its turn ends in an error, and never asks for you when Codex reviews a request by itself. (#1470)
- A coordinator's sidebar card shows a new worker and its new progress line again without a reload: one refresh of the session list that never answers no longer stops every later one. (#1436)
- Crew cards in a coordinator's chat: a report's own words show even when its task has a long title, and the start card shows its whole title, each worker's state and its command only when that is a plain `mesa worker` call. In the Crew panel, a follow-up's card says it is the same worker and branch. (#1496)
- Write PR text and Generate commit message: when the agent puts its answer in a code block, the title and message now come out clean, not as a line of backticks. (#1474)
- Put it on GitHub: the button now installs the GitHub CLI and signs you in first when needed, and it no longer shows for a project whose repository is on another host. A project that is only on your Mac offers it in its Reviews, Git and Overview tabs and on a bot's GitHub connector, and when gh is signed in to more than one account you pick which one creates the repository, without switching gh's active account. (#1499)
- Light theme: Claude Code's dark output reads well in a light terminal, its prompt rows light grey instead of black bars and its yellow, green and cyan text darker, and the selected tab of a session's side pane stands out in both themes.
- Bots that ask first no longer ask before each Mesa command of their own, such as `mesa worker`, `mesa reports` or `mesa show`, or before `ls`, `cat`, `git status`, `git diff` and `git log`.
- An empty Gemini `mcp_config.json` (or any empty settings file Mesa edits) reads as no settings instead of "not valid JSON".
- Plan limits still show when an agent reports a limit without saying which window it covers: `mesa usage limits` and the app call it the Plan limit, where the read used to crash. (#1463)
- The Office fills the window: its rooms grow to the full width and height, as large as still shows them all, and the line with a session's details no longer covers a room. (#1497)
- Sidebar: a session in a project added with `mesa register` while the app is open shows under that project instead of under Other. (#1496)
- Quitting Mesa closes the window again, from the quit question or with the question off, instead of showing "Could not close Mesa: Command plugin:window|close not allowed by ACL". (#1434)
- `mesa sessions` lists your sessions again when another profile holds a queued or never-started session, and the commands that read session records no longer crash on a record missing an optional field. (#1432)
- Asking bots from Slack is safer: an answer that holds a Slack token is never posted, what people ask there never reaches your vault, and someone you remove from the list is not heard even when their question was already waiting. A mention that Mesa could not take at first is tried again by itself. (#1495)
- The Slack row says Connected within seconds of connecting, not after up to half a minute of "Not listening". (#1496)
- Plan limits are safer and more honest: a Codex reset whose answer was lost can never spend a second credit however late you try again, a limit past its reset no longer shows its old percent, the status bar says why a check failed, and Use reset stays available when a session hits the limit. (#1464)
- Plan limits match the agents' own numbers: Claude Code's limits show when they reset, a Codex free plan's 30-day limit reads Monthly instead of Weekly, and Claude's extra usage no longer stands in for a plan limit in the status bar. (#1461)
- Usage prices Claude Fable 5.2, Opus 5.6, Sonnet 5.6 and Codex's GPT-6 Astra instead of showing n/a, prices fast mode at its list rate, and reprices past usage when a price changes. A model Mesa has no price for yet can be priced with `usage.prices` in the profile config. (#1294)
- Vault search finds notes for a phrase: a search of three words or more also lists the notes holding at least two of its words, after those holding all of them, so agents' searches and Mesa's note advice stop coming back empty. (#1278)

## 0.8.1 - 2026-11-26

0.8.1 also carries everything listed under 0.8.0 (Cloud Logs, the Logs panel and sidebar tabs), which was tagged but never published on its own.

### Added

- Deploys in Cloud Logs: the Explorer's histogram and an error's chart mark each Cloud Run, App Engine or GKE deploy in its service's colour, an error that started soon after a deploy says which one, and `mesa logs deploys` lists them. The query bar now suggests real field names and their most common values. (#1269)
- Ask in Cloud Logs now investigates like a backend developer: it reads a summary of the whole range (error groups, counts per service, deploys), keeps each stack's Caused by chain, opens the code a stack names in the project its services map to, streams its answer with the model, time and cost under it, and Fix in session hands the whole investigation, queries and cited entries to the new session. (#1270)
- Whole requests in the Logs panel: a request id's menu, on the request chip or a line that names one, shows every line of that request across the project's containers, terminal sessions and log files in time order, or sends them all to the agent with their sources named. (#1268)

### Fixed

- The Logs panel no longer shows an agent session's own screen as a server log: only plain terminal sessions, containers and log files are sources, and with no source picked for a project the panel lists them and asks which to show. (#1264)
- Labels in the sidebar tab bar now shows at the sidebar's usual widths: each tab gets an equal share, long names end in an ellipsis with the full name in a tooltip, and counts sit as small badges on the icons. When the sidebar is too narrow even for that, the tab style picker says "Needs a wider sidebar" under the style it could not fit. (#1272)

## 0.8.0 - 2026-11-26

### Added

- Cloud Logs: a Logs tab in the sidebar reads Google Cloud Logging for all your GCP projects with your own `gcloud` sign-in. It opens on Error Reporting's error groups, leaves load balancer and system noise out, lets you explore entries by service, field and trace, and answers questions in a conversation that cites the entries it used and can start a session to fix an error; set it up in the tab, picking projects from a list filtered as you type and envs suggested from your GKE clusters and Cloud Run services, or with `mesa logs setup`. When gcloud needs you to sign in again, the tab's Sign in to Google Cloud button runs `gcloud auth login` for you and reads again once you finish in the browser. Explorer's fields pane lists your app's own fields first, with search, value bars, include and exclude, and up to two fields pinned as columns. (#1259)
- Logs panel: a session with a project gets a Logs button that shows its local servers' output live, however they run (Docker containers, server sessions, a JetBrains IDE's console, any terminal through `mesa logs run`, or a log file anywhere), folds stack traces to your own code, filters to one request from its id, groups identical errors, mutes noisy lines, copies an error with its full stack ready to paste in Slack, Jira or a pull request, and sends the lines you pick to the agent to explain or fix, or starts a session with them; it can take the whole session area, and a project can hide it. (#1258)
- Customize the sidebar's tabs: right-click the tab bar to hide Reviews or Logs, drag tabs into your own order, and pick Labels, Compact or Icons; Settings and `mesa sidebar tabs` do the same, and a hidden tab still opens from Search and shows its count in Notifications. (#1262)

## 0.7.1 - 2026-11-25

### Added

- Open web links in your default browser: Settings > Terminal & Editor > Open web links in sends a link clicked in a session terminal to your default browser instead of Mesa's Browser. (#1256)

### Changed

- The Sessions tab's Archived section groups archived sessions by project and adds a search over title, project and id. The Usage dialog's note now counts the sessions it could not read, by reason, instead of listing every id. (#1252)
- Try unproven automatic decisions is on by default: with a Decision model chosen, it acts on its own at every site where it passed the quality check, its advice marked experimental. Turn it off in Settings > Advanced. (#1256)

## 0.7.0 - 2026-11-20

### Added

- Command cards in Chat: a slash command such as `/usage`, `/model` or Codex's `/status` shows its panel in the chat in its own colours, live while it is open, with Esc, arrow, Tab and Enter keys to drive it and Open in terminal for anything more. (#1176)
- Chat mode for sessions: switch a Claude Code or Codex session between Terminal and Chat from its header or with Cmd+Shift+J, read its prompts and replies as a conversation with formatted Markdown, and type into the same running agent from the composer. Settings > Terminal chooses which view new sessions open in, and `mesa chat <id>` prints the conversation. (#1174)
- Prompts and tool steps in chat: a permission or question prompt is answered from the chat, and what the agent did between replies shows as one row such as "Read 3 files, ran 2 commands" that opens to the steps. (#1175)
- Slash commands in chat: typing `/` at the start of the composer lists the commands and skills your session's agent has, Claude Code or Codex, and `mesa commands` prints the same list. (#1173)
- Leftover tmux servers in the Doctor: it lists the tmux servers left behind by profiles you deleted, and Stop them (or `mesa doctor --fix`) shuts them down, leaving alone any used within the last hour. (#1237)
- Unread sessions stand out on the phone: in the Agents list a session with news you have not read is tinted green, as on the Mac, and opening it on the phone marks it read. (#1244)
- Chat (beta) answers and stops from the keyboard: a permission or question card shows its options numbered, a number key selects one and Enter gives it, and while the agent works the Send button becomes Stop and Esc stops it, also from the CLI with `mesa interrupt`. (#1232)
- Model, effort, mode, context and usage controls for Structured sessions: a row under Chat's composer shows what the agent confirmed and changes it while the session runs, and `mesa sessions model`, `mesa sessions mode` and `mesa sessions controls` do the same from the CLI (Codex takes a new model and effort from its next turn). (#1213)
- Structured sessions on the phone: a session's screen shows the same chat as the Mac's, a reply growing as the agent writes it, and a reply sent from the phone reaches the agent through Mesa. (#1215)
- Prompt suggestions in Structured chat: after a turn, the prompt Claude Code predicts you send next shows dim in the empty composer, Tab or the Right arrow takes it and typing replaces it, and `mesa chat --json` includes it as `suggestion`. (#1221)
- Answer a Structured session's permission and question requests from Mesa: the card in the app, the phone and `mesa answer` allow (always, where Claude offers it) or deny with an optional reason, approve or decline a Codex command, and send an AskUserQuestion answer back as the chosen options or your typed text. (#1212)
- Messages reach Structured sessions: `mesa send`, child reports and `mesa reports --deliver` go to the agent through Mesa, a message sent mid-turn says it is queued, `mesa chat` shows a reply as it streams, and `mesa chat --follow` prints each new or changed item as a JSON line. (#1208)
- Settings and model cards in Structured chat: `/config` opens a searchable form of every setting the agent lists, with switches, choices and current values, and each change shows the agent's answer in the card; `/model` opens the same model and effort picker as the composer's footer, and `mesa sessions config` reads the current values from the CLI. (#1219)
- Usage and context cards in Structured chat: `/usage` shows each limit as a bar with when it resets and what contributes to it in a collapsed list, `/context` shows the window used and each category's share, and each card keeps the raw text one click away; the usage popover under the composer shows the same bars. (#1220)
- Structured view for Codex sessions: `mesa open --agent codex --view structured` (or Structured as the default in Settings) runs Codex through its app-server under Mesa, with its reply in `mesa chat` as it streams and a message sent mid-turn steering the turn, and the Terminal | Chat control (or `mesa sessions view`) switches it to Codex's own TUI on the same thread and back. (#1210)
- Structured view for Claude Code sessions: `mesa open --view structured` (and `mesa worker --view structured`, or Structured as the default in Settings) runs the agent under Mesa in its window, streaming every event to a journal that `mesa logs` prints. (#1207)
- Switch a Claude Code session between Structured and Terminal view: the Terminal | Chat control (or `mesa sessions view <id> structured|terminal`) stops one and resumes the same conversation in the same window, and while the agent is working it asks first, with Interrupt and switch or Cancel. (#1211)

### Changed

- Mesa uses far less CPU while it watches your sessions: the app now keeps one helper process for its commands instead of starting a new one for every refresh, about half the CPU and one process instead of dozens a minute. (#1230)
- The Chat view is now labelled Chat (beta) in the session bar, the switch dialog and Settings; Terminal stays the default for new sessions. (#1223)
- Chat mode reads like a designed chat: one wide column from the replies to a composer docked as a card at the foot, tables drawn as tables, inline code as chips, times on hover, a + to attach an image, and an Edited card after each turn that changed files, whose See all opens the diff. (#1180)
- Mesa refreshes the board with about half the CPU: it asks Claude Code for its list of running sessions at most once a minute instead of on every refresh, and every Mesa command and hook starts faster. A Claude session started outside Mesa may take up to a minute to appear. (#1236)
- Agent hooks and mesa commands run about four times lighter while the app is open: they hand their work to the app's helper process instead of loading all of Mesa each time, and still run on their own when the app is closed. `mesa phone serve` and the commands that wait (`mesa wait`, `run`, `check`, `sources connect`, `vault capture`, `import` and `import refresh`) always run as their own process. (#1242)
- The /config card in Chat reads like a settings screen: one list grouped by topic, each setting with a readable name, a short description and one control, and settings at their default marked Default with a reset once changed, and Escape clears the search before it closes the card. (#1235)
- Cheaper coordinator wakes: a child report now asks the coordinator to act in one batch of commands, and mesa worker, open, stop and progress no longer print the whole session record, goal included, back to an agent that just typed it. (#1167)
- A session's chat and the phone's view of a watched session update with less work: each write to a long transcript reads only its new lines instead of the last 2 MB again, about ten times less CPU and a third of the memory peak. (#1241)
- Work on the phone: tickets are grouped by status (In Progress, Ready, Merged and the rest, done ones folded) with a chip per followed view as on the Mac, pull requests get a counted chip per review status, and the app remembers the tab's PRs or Tickets choice, the project, the view and the Agents filters when you leave and come back. (#1165)
- Quieter child reports: a coordinator is no longer woken just because a worker's turn ended without a report or a worker is waiting on you. That news arrives with the worker's next report, or alone after 15 idle minutes, which cut about a quarter of the tokens coordinators spent on reports. (#1166)
- Lighter sessions: Claude Code, Codex and Antigravity sessions now read and save the vault and ask the Decision model through the mesa CLI and its skills, so each session no longer keeps two Mesa server processes of about 50 to 70 MB running. Run Update hooks once so Codex runs the mesa commands without asking and Antigravity drops Mesa's old server entries. (#1239)
- Chat (beta) acts faster: sending, answering a permission or question, and changing the model, effort or mode now run inside the chat's open live stream instead of starting Mesa again each time, so an answer lands in under a tenth of a second and a model or mode change in about a third. (#1225)
- Chat (beta) answers at once: a model, effort or mode you pick shows straight away with a spinner until the agent confirms, a prompt or slash command shows the moment you press Enter, a permission or question card appears as soon as the agent asks, and a slash command run again shows its card again. (#1224)
- Chat (beta) picks its model and mode as Claude Desktop does: the footer opens a menu with the models by name and number keys 1 to 4, an Effort submenu and More models, and a Mode menu that names each mode and what it does, for Claude Code and now Codex too, whose approval presets can change mid-session; typing /model opens the menu instead of a card. (#1231)
- Chat on the live stream for Structured sessions: a reply appears as it is written and settles in place, the slash menu lists the commands and skills the session's agent reported, and slash commands show their output as text instead of a card read off the terminal. (#1214)

### Fixed

- The app window no longer scrolls as a whole: a trackpad scroll or a focus change can't push the title bar out of view and leave empty space at the bottom. (#1217)
- Session cards show the agent's last reply as plain text: no stray asterisks, backticks or list dashes from its Markdown. (#1248)
- Slash commands in Chat put the command you typed in full first, so typing /usage and pressing Enter runs /usage, not /usage-credits. (#1247)
- Switching a Claude Code session to Chat no longer ends it when Claude's experimental Code Mode is on: Claude resumes a Code Mode conversation only in its terminal, so Mesa now says so and keeps the session in Terminal view; restoring such a session reopens it in Terminal view. (#1250)
- Switching a session between Terminal and Chat keeps it in the same window, so the app's Terminal goes on showing that session's agent instead of another session's. (#1226)
- Copying from a session's terminal keeps box drawing, accents and other non-ASCII text intact, instead of pasting as garbled characters like `‚îÇ`. (#1216)
- The app no longer grows in memory as you click through sessions: it keeps the selected session's terminal and the three you looked at most recently, and closes older hidden ones, which attach again with their history when you select them. (#1240)

## 0.6.0 - 2026-11-14

### Added

- Mesa for iPhone is in private beta on TestFlight: after this update Mesa shows a one-time dialog with the invite form and its QR code, and `mesa phone beta` prints them. Request an invite with your email, then on your Mac open Settings > Phone, press Pair phone and scan the QR code with the app. (#1163)
- Move to In Progress, auto-merge and hunk staging: starting a session from a Linear, Jira or ClickUp ticket can move it to In Progress (a switch in the start Options), a GitHub pull request can be set to merge itself once its checks pass, and the Git tab stages or unstages one hunk at a time. (#1160)

## 0.5.3 - 2026-11-14

### Added

- Archive a child session from its row in the sidebar: hovering a worker row under its orchestrator shows an X that archives it, and its right-click menu archives or marks that child, not the orchestrator. (#1158)

### Fixed

- The phone's output terminal fits the phone again: opening it holds the session's window at the phone's size, and the Mac's terminal shows Your phone is in control with Take back to size it to the Mac again. (#1159)

## 0.5.2 - 2026-11-13

### Added

- A live line in the phone's session chat: while a session works, the bottom of its chat says what the agent is doing right now, such as "Running pnpm test", "Reading tide.ts" or "Thinking", and the step turns into its usual row once it finishes. (#1154)

## 0.5.1 - 2026-11-13

### Added

- The phone's session chat shows what the agent did between its replies: its commands, reads, searches, edits and reasoning, as one line per turn that opens to each step. A tap shows a step's output or thinking, or opens an edit's diff, and `mesa review responses --json` lists the same steps. (#1149)
- The phone talks to your Mac directly: on the same Wi-Fi or over Tailscale, replies and answers go straight to the Mac instead of through Mesa's relay, and the phone switches back to the relay on its own anywhere else. Settings shows which path each paired Mac is on. (#1136)
- Mark all read on the phone: the Inbox marks every notice read from a button beside its title, and a finished session in Agents swipes left to Archive. `mesa notifications read --all` does the same from the terminal, and the Mac's Mark all read now takes one step. (#1131)
- Formatted descriptions on the phone: a pull request's description and review threads, and a ticket's description and comments, now show their headings, lists, task boxes, links, code and tables as GitHub does, with collapsed sections that open on tap, and a pull request's changed files and line counts sit right under its title, one tap from the file list. (#1140)
- Tab badges on the phone: the Agents tab shows how many sessions and decision gates need you across your paired Macs, and the Inbox tab how many notices are unread, both kept current while the app is open and capped at 99+. (#1127)
- The phone's Usage chart responds to touch: tap a day or drag across the last 14 days to see that day's estimated cost, the sessions it leaves out and the models that made it up, with a labelled scale so a small day still reads beside a large one. (#1150)

### Changed

- The phone's Agents tab lists the most recently active session first in Needs you, Working and Done, matching the time each row shows, and keeps that order through the Unread and project filters. (#1148)
- A session's output on the phone is a real terminal: it shows the session's own screen in its colours, sized to the phone while you watch, follows what it prints as it comes, keeps still when you scroll up with a button to jump back, and copies the lines you long press. (#1151)
- Live session screens on the phone: an open session's new replies, and a terminal's output, now arrive as soon as your Mac has them, pushed by your Mac instead of asked for every few seconds. A Mac on an older Mesa keeps working as before. (#1132)
- A session's chat on the phone reads cleanly: the agent's replies show formatted, with bold, code, lists, links and headings, under a solid bar whose back, output and menu buttons show in light and dark; the terminal output moved behind the bar's output button, without Claude Code's and Codex's screen chrome. (#1145)

### Fixed

- The phone's one-line fields, such as the pairing link, the branch of a new session and the terminal's command line, now center their text and no longer cut off the tails of letters like p and g. (#1130)
- Phone listener after an update: when Mesa updates, the listener that answers your phone restarts on the new version, so the phone gets the update's fixes without a manual restart; Settings > Phone says which version answers it if it could not restart. (#1137)
- Pairing the phone again right after unpairing it now keeps the new pairing instead of dropping it. (#1141)
- Usage totals for today, the last 7 days, this month and each day now show the estimated cost of everything that can be priced, with a note such as "excludes 2 sessions", instead of Unknown when a few sessions or models have no price, on the Mac and on the phone. (#1139)

## 0.5.0 - 2026-11-13

### Added

- Haptic feedback on your phone: a success tap when pairing, a reply, an answer, a new session or a merge lands, a warning when a guardrail or a conflict holds one back, an error tap when it fails, and a light tick when you change tabs or choices. Turn it off with the Haptics switch in the Mac tab. (#1117)
- Several Macs on one iPhone, and terminals from the phone: the iPhone app pairs with more than one Mac or profile, lists all their sessions in Agents with a filter per Mac, and unpairs each on its own; a plain terminal session opens with its live output, a command line and a key row (Ctrl, Esc, Tab, arrows, Enter), and `mesa type` and `mesa keys` do the same from the CLI. (#1104)
- The Inbox and usage on your phone: the Inbox tab lists the Mac's notices with their read state and opens the session or decision each names, and Usage shows estimated cost today, by day and by session with each session's context, and the cost alerts. Settings also picks which pushes the phone gets: when away, always or never, and finished turns on or off. (#1095)
- Pull requests on your phone: the Work tab's PRs list shows the pull requests that need you in Mesa's buckets, and a PR's screen shows its checks, description, your threads and drafts, and its files in the diff viewer; from there you can start a review session, reply to or resolve a thread, discard a draft, send a failed check to the session on the branch, and merge. On your Mac, Resolve on a PR's threads and `mesa prs resolve` do the same for a thread. (#1111)
- Start work from your phone: in Mesa's iPhone app, the + on Agents starts a session on any project with a goal (your saved prompts and a kept draft), the agent, a checkout, new or existing worktree and branch, and an optional session to wait for, then opens it once you confirm; the guardrail checks the goal first. The Work tab lists each project's followed tickets, assigns one to you and starts a session from it, and Past conversations searches your Claude Code and Codex history across projects and resumes one. (#1101)
- Replies your phone queued, on your Mac: a session's view lists the replies your phone queued while it worked, under the prompt box, each with Remove, and `mesa queue list` and `mesa queue remove` do the same; a removal reaches the phone within seconds. (#1098)

### Changed

- Cheaper Explore agents: in a Mesa session, Claude Code's Explore subagent now runs on Haiku whenever the agent starts it without naming a model, instead of on the session's own model. (#1119)
- A session on your phone now reads like a messages app: the conversation runs oldest to newest with the latest reply just above the reply bar, your own messages as bubbles on the right and the agent's replies full width. It opens at the bottom and stays there as replies arrive; scroll up and it holds still, with a Jump to latest button that counts what came in. Scrolling to the top loads older replies, and queued replies, the pending prompt and the session's output (its last lines, tap to see all) sit at the bottom of the same flow. Your messages and older replies need the Mac on this release; an older Mac still shows its last 5 replies. (#1114)
- The phone listener uses far less of your Mac: it looks at your sessions only when one changes, or every 15 seconds, instead of every 2 seconds, and the phone says your Mac is slow to answer, not asleep or offline, when it heard from it in the last minute. (#1116)
- The phone's tabs are now Agents, Inbox, Work, Usage and Settings: each title sits right under the status bar at the same height, Agents searches from a button beside its title, the Inbox lists the newest notice first and marks one read with a swipe, and the Vault tab is gone. (#1125)

### Fixed

- A session that finished its turn while a server or monitor keeps running in the background now gets its child sessions' reports, instead of holding them until that work ends. (#1121)
- The phone's Agents tab lists the same sessions as the Mac's sidebar: finished sessions and Mesa's own runs, such as Vault captures and Setup sessions, no longer appear there. (#1103)

## 0.4.1 - 2026-11-13

### Added

- Review a session's work on your phone: Mesa's iPhone app opens a session's changes file by file with lines added and removed, pages through a large diff as you scroll, and sends a note on the lines you tap, or on a passage of a reply, to its agent through the guardrail. It also stages, commits (with a message you type or one an agent writes), pulls, pushes and switches branch, and browses, searches and previews the session's files. (#1092)
- A coordinator's crew on your phone: its session screen lists its workers with their state, branch and newest report, and its task graph with ready tasks first, and merges a worker's branch back, listing any conflicting files. Decision gates wait in Needs you and resolve from the phone, with the Decision model's advice and each option's probability beside the options. (#1091)
- Answer prompts from your phone: in Mesa's iPhone app, Needs you shows what each waiting session asks in one line, and its session screen shows the prompt as a card with the same options you have at the Mac, so you can allow a command or answer a question away from the desk; a prompt already answered at the Mac is refused as moved on. (#1090)
- Reply to a session from your phone: Mesa's iPhone app, coming next, gets a reply bar on each session with your saved prompts, a photo or screenshot, drafts that wait for you, and a menu to stop, resume, fork, hand off, rename or archive it. A reply to a working session waits on your Mac until its turn ends, and the guardrail checks every reply as it does `mesa send`. (#1093)

### Fixed

- A session's card lists only children you can open: Vault capture runs and children that have ended no longer appear as rows, selecting the card no longer tints its children's rows, and a child's row turns green while its reply is unread, as a card does. (#1097)

## 0.4.0 - 2026-11-12

### Added

- Answer a waiting session's prompt from Mesa: a session asking to run a command or make an edit, or asking a question, shows the prompt as a card with its options as buttons, and `mesa prompt` and `mesa answer` do the same from the command line.
- Pull requests on session cards: a session whose branch has a pull request shows its number on its card, coloured open, draft, merged or closed, and a click opens it in the browser.
- Session cards say what each session did: a card shows the lines its work added and removed after its branch, and its agent's last reply in one line, with the whole reply on hover. Compact cards hide both.
- Child reports: a session started from another now tells its parent by itself when it finishes a turn, waits on you, or ends, with its last reply, typed in once the parent is idle; `mesa reports` lists what is waiting, and Settings > Notifications turns it off.
- See a session's workers at a glance: a session with children has a Crew toggle beside Diff, listing each worker's state, newest report, branch and changed lines, with Send and Stop on each row. `mesa sessions <id> --children --json` lists the same.
- The Crew panel shows the tasks a session coordinates: each task's state, what it waits on, and its worker (click to open it), with Start on a ready task and the reason on a failed one. A session with tasks has a Crew toggle before it has any worker.
- Decision gates: an agent can put a choice only you may make on a planned task with `mesa gates create`, the task waits as blocked and shows in your Inbox, and once you pick an option with `mesa gates resolve` the agent that planned it gets your answer.
- Workers report their own outcome: a session started by another finishes with `mesa report done`, `failed` or `blocked`, and its parent gets that outcome and the files it names instead of reading it out of the last reply. The session's details show what it reported.
- Generate commit messages: the Git tab's Generate button, and `mesa git message`, have an agent write a commit message for what is staged, following a recipe each project can change in Settings > Projects.
- Discard changes in the Git tab: each changed file has Discard changes, on its row and its right-click menu, and Discard all throws away every change, both after a confirmation that lists the files and says untracked ones are deleted. `mesa git discard` does the same and needs `--yes`.
- Fix a failed pre-commit hook with an agent: when a commit's pre-commit hook fails, the Git tab offers Fix with AI, which hands the hook's output to the session working in that checkout, or starts one, to fix and stage it. `mesa git fix` does the same.
- Draft pull request text: Write PR text in the Git tab's Remote panel, and `mesa git pr-text`, have an agent write a pull request title and body for the branch, editable and ready to copy, from a recipe each project can change.
- Resolve conflicts with an agent: a checkout stopped in a merge, rebase or cherry-pick shows a banner in the Git tab, its conflicted files marked, and Resolve with AI hands them to the session working there, or starts one, to resolve them, run the tests and continue. `mesa git resolve` does the same.
- Keep the Mac awake: Settings > Sessions can stop the Mac from idle-sleeping while any agent is working, or always while Mesa is open, and the title bar shows a coffee cup while it does. `mesa awake` sets and reads it.
- Merge a worker back: `mesa merge <worker>`, or Merge into parent on the Crew panel, brings a worker's branch into its parent's checkout, and on a conflict stops cleanly and names the files.
- Checks for agents: set a project's check command (Settings > Project, or `mesa projects set <project> check "pnpm verify"`) and `mesa check` runs it, printing one line when it passes or only the errors and the log path when it fails, so long test and build output stays out of an agent's context. The session actions menu has Run check.
- `mesa wait` blocks until the sessions you name are idle, waiting on you, or over, so a script or headless run can wait for an agent without polling the board.
- `mesa worker <project> "<task>"` starts a worker in one command: a child of the session that runs it, in its own worktree, with the task as its goal and the worker brief. In the app, a session's actions offer New worker, which asks for the task.
- Send review notes to any agent: Send notes on a Session diff, and `mesa review notes send --to`, deliver the notes to another live session in the same checkout, its parent or children, or a new agent started there, and `c` starts a note on the focused diff line.
- Phone pairing: Settings > Phone and `mesa phone pair` show a QR that Mesa's iPhone app, coming next, scans to pair with this profile; what passes between them is sealed, so Mesa's broker cannot read it.
- Phone pushes: Mesa's iPhone app, coming next, gets a notification when a session asks a question, needs permission or finishes a turn while you are away from the Mac, sealed on your Mac so Mesa's broker never reads it. Settings > Phone already picks when to push and how many idle minutes count as away, and `mesa phone push-test` sends a test push. (#1074)
- Your sessions on your phone: Mesa's iPhone app, coming next, lists every session on your Mac in its Agents tab, grouped Needs you, Working and Done and updated live, and opens one to its goal, latest replies and output. Your Mac already answers it with the Mesa app open or closed, through `mesa phone serve`, which pairing sets to run in the background. (#1077)
- Local URLs from sessions: a Globe in the title bar counts the local addresses sessions' dev servers printed that are still listening, and its menu opens one in the browser or goes to its session. `mesa ports` lists them.
- Merge a pull request from Mesa: the pull request screen has a Merge button with squash, merge commit or rebase, and `mesa prs merge` does the same through gh. A pull request with failing checks or a conflict is merged only once you confirm, and never past branch protection.
- Child reports reach a busy parent: when a Claude Code or Codex parent's turn ends with news from its child sessions waiting, it goes straight on with that news instead of waiting to be idle. Run `mesa hooks install` (Codex asks you to review its hooks once more) to turn it on.
- Resolve decision gates in the app: a gate's notice in the bell menu, and its blocked task's row on the Crew panel, show the question with one button per option, and one click gives the agent your answer.
- Notes on the Session diff: hover a line and click its +, or drag over several, to write a note for the agent; Send notes sends every unsent note as one prompt, and each note then shows Sent, or Stale once its lines change.
- Notes list: the Session diff lists a session's review notes by file beside the diff, with Copy all and Clear sent; a sent note whose lines the agent changed reads Changed since sent, and Resolve hides it once checked.
- Send review notes: `mesa review notes send` sends a session's unsent notes, or one file's, to its agent as one prompt, each with the lines it quotes, through the guardrail.
- Review notes: `mesa review notes add` keeps a note on exact lines of a session's diff, committed work included, as a draft that quotes those lines and shows when they change.
- Review voice: write how you comment on pull requests in your profile's `prs/voice.md`, and review sessions draft every comment that way. `mesa prs voice` and Settings > Sessions > PR reviews show the file and whether it is set.
- Progress line on session cards: an agent runs `mesa progress "<text>"` to say what it is on now, and its card shows that line under its state until the session ends.
- Setup beside the agent: with Run setup set to Beside the agent in Settings > Git & Worktrees, a new session's worktree setup runs in its own window next to the session while the agent starts at once, and a setup that fails shows up in the Inbox naming that window.
- Sleeping sessions: turn on Settings > Sessions > Sleep finished sessions, and a Claude Code or Codex session you have read and left idle quits its agent after 30 minutes, 2 hours or 8 hours to free its memory. Its card shows Sleeping, and `mesa wake` reopens the same conversation in the same session.
- Plan work as tasks with dependencies: `mesa tasks create "<spec>" --graph <name> --deps <id,id>` records a task, ready when what it waits on has succeeded, and `mesa tasks --ready` and `mesa tasks show <id>` say what can start and what holds the rest.
- Start planned tasks with workers: `mesa worker <project> --task <id>` starts a ready task, and the worker's `done` or `failed` report settles it, so the tasks waiting on it become ready on their own. A worker that ends without a report, or three failed starts, fail the task; `mesa tasks retry` and `mesa tasks cancel` manage the rest.
- Sleeping sessions wake by themselves: opening one in the app, `mesa send` to it, or a child report or PR event for it reopens its conversation first, then the prompt is typed.
- Worker brief: a session started from another with a goal now learns it is a worker, that its last reply each turn goes back to its parent, and not to poll; the mesa skill teaches the orchestrate flow, and session details show which session a child reports to.
- Workers on a cheaper model: `mesa worker` and `mesa open` take `--model` and `--effort` (Claude Code and Codex), kept for a resume, and the New worker dialog has Model and Effort selects, so mechanical work can run on Sonnet instead of the default model.
- Workers ask their parent questions: `mesa report question` gives the question an id, the parent answers it with `mesa reports reply`, and the answer comes back as the worker's next prompt. A parent's session details list its open questions, each with a reply box.
- Worktree sizes: a project's Worktrees cards show each worktree's size on disk and the total, and sort by name, size or age, so the biggest are easy to find and remove. `mesa worktrees list --sizes` does the same.

### Changed

- Inside a session, `mesa sessions --json`, `mesa sessions <id> --children --json` and `mesa show <id> --json` print a compact view, a few fields per session, so an agent checking its workers rereads about 87% fewer bytes; `--full` prints every field. Outside a session, and in the app, nothing changes.
- Faster Claude Code turns in Mesa sessions: the hooks that only log, such as the one after every tool call, now run in the background, so Claude Code no longer waits on Mesa. Run `mesa hooks install`, or Update on the hooks card, to get them.
- The Session Board updates the moment an agent's state changes, and the app runs far fewer background checks: it looks when a hook event lands instead of every two seconds, with a slow check every 10 seconds (30 while the window is in the background) as a fallback.
- Session cards keep more: an ended session's card still shows its last reply, and the `+added -removed` count includes new files that are not committed yet, matching the crew panel.
- Pull requests on session cards: a card now finds its branch's pull request even when it is older than the newest 100, and compact cards show the number too, on the title row.
- A large `node_modules` now carries into a new worktree: when the checkout and the worktree share one APFS volume, a clone takes almost no disk, so it may carry up to 250,000 entries, while a plain copy keeps the 2 GiB and 50,000-entry limit.
- Cheaper skill runs: commit and pull request text and session summaries now run on Haiku, and import notes on Sonnet, instead of your default model, so Mesa's own background work costs a fraction of what it did.
- The Crew panel shows a coordinator's work at a glance: a count by state over a progress bar, your pending choices first, then one card per task with its worker folded in, saying what it is doing now and what it waits for by task title.
- The Crew panel and a coordinator's worker rows colour each state: done reads green, working blue, waiting on you amber and failed red, in the progress bar, on each task's icon and status line, and on the sidebar's worker icons. In the light theme the waiting and idle colours are darker so they stay readable.
- Fairer patches for generated commit messages and pull request text: the patch they read is 60 KB, split fairly by file, so a lockfile or generated file no longer hides the source changes after it; a cut file says how much of it is not shown.
- The Git tab shows which checkout it is on: a labelled picker beside the branch name names the checkout's folder ("Main checkout" for the registered one), and its list marks any checkout stopped in a merge, rebase or cherry-pick.
- Leaner skill runs: Mesa's own runs (vault capture, git text, session summaries, import notes) start without your MCP servers, user settings, plugins and hooks, mounting only mesa-vault where they need it, so each starts from about 19k tokens of context instead of 44k.
- The Session Board looks faster while your Claude Code sessions are active: it skips asking Claude Code for its session list when every session's latest hook already says what it is doing.
- Faster Output log reads: Mesa reads only the end of a session's Output log when it needs its last lines, so the title bar's dev server links and skill runs stay quick with long logs.
- Send notes repeats the review notes still open: a second send includes every sent note not yet resolved, under "Still open from the last round" with its lines as they read now, and the Session diff header counts the notes the next send holds.
- Quieter workers: a worker's brief tells it to send its parent no progress messages, its report being the one message, and the mesa skill tells a coordinator to take a worker's evidence as given and rerun its checks only where there is a gap.
- Shorter child reports: a worker's report keeps about three sentences (600 characters), and `mesa report done --details <file>` names a file with the rest, which the parent sees as a path in the report, the Crew panel and the session details, and reads only when it needs to.
- Held child reports: a worker's finished turn reaches its parent only once the worker has stayed idle for two minutes, so a worker mid-way through many turns wakes its parent once, with its siblings' reports in the same prompt. Settings > Sessions sets the hold, or turns it off.
- Resolve with AI hands over every conflict: the agent gets all the conflict hunks in a file beside the checkout's git data, not just the first 5 KB.
- Sharper PR reviews: a review session now scores each finding from 1 to 10 and leaves only those scored 7 or higher as draft comments, and it looks for reuse, simpler code, duplication and modules doing more than one job, not only bugs.
- Parallel worktree setup for every project of a session: with `setupWhile: parallel`, each project a session adds with `--with` runs its setup in its own Setup session beside the agent, opened in that project's worktree, instead of holding up the start.
- Setup beside the agent now runs in its own Setup session, a child of the session on the board: open it from its card or from the Inbox notice when it fails, and stop or remove it like any session. The agent is told about it even when it started without a goal.
- A coordinator's workers now sit inside its sidebar card, one row each with its state, task title and what it is doing now; a click opens the worker. Setup sessions no longer get their own cards: a failed setup shows as a red mark that opens it.
- Session switcher puts what needs you first: with nothing typed it lists sessions waiting on a permission or a question first, then unread ones, then idle ones, and typing a branch or a pull request number like `#123` finds its session.
- Vault capture saves less: it keeps only decisions and findings a later session will still act on in a month, at most 3 at a time, and skips review rounds, passing status and details that belong in the code.
- Vault capture runs on Claude Haiku: the run that picks what a session saves to the vault no longer uses your default model, so it costs about a twentieth of what it did on Opus.
- Coordinator rules and a nesting cap for workers: the mesa skill tells a coordinator to start every worker and end its turn, and to use its own subagents for small work; a worker starts no workers unless its task asks; and workers nest at most 4 deep, with each worker's depth shown in its session details.
- Faster worktrees that carry ignored files: a new worktree now copies the files and folders you list, such as `.env` or `node_modules`, as APFS clones that take almost no disk, and stops with a warning instead of copying more than 2 GiB or 50,000 entries. The setting is now `worktrees.carry`, in Settings > Git & Worktrees; the old `carryIgnoredDirectories` still works.
- Faster session starts on a new branch with fetch on: Mesa now fetches only the branch's base, such as `origin/main`, instead of every remote, and reuses a fetch from the last 30 seconds. When the fetch fails, the session starts from the local copy with a warning instead of not starting.
- Cheaper reads across many files: Claude sessions are told to ask an Explore agent on Haiku for a question spread over many files and keep only its answer, so the files are not carried through the rest of the session. (#1085)

### Fixed

- A session an agent queues with `mesa open --after` is now that agent's own child: it gets the worker brief and reports back to it, not to the session it waited on, which is over by then.
- Going back to an earlier Mesa no longer breaks it: settings a newer Mesa wrote to your profile's config are ignored instead of stopping every command and hook, and `mesa doctor` names each one it ignores, which also catches a typo in the file. (#1088)
- A session's workers stay with it after a restart or a handoff: when a parent is resumed or hands off, its children sit under the new session on the Board and in `mesa sessions --tree`, their reports and questions go to it, and a worker that hands off keeps reporting to its own parent. `mesa show <id> --json` adds `parentNow`.
- Send notes on a plain terminal's diff sends the notes to a new agent instead of failing, and a send that fails says why in its toast.
- Long messages reach the agent whole: a message of 2 to 3 KB that Mesa typed into a Claude Code session, such as Fix with AI's hook output or Resolve with AI's conflicts, lost its start. Mesa now pastes long messages.
- Worktree setup and teardown written as one command string, such as `["node --test test/"]`, now get a warning showing the split form, `[node, --test, test/]`, when you save them in `mesa config set`, a project's mesa.yaml or Settings, and their failure says why instead of a bare exit 127.
- Setup sessions show how their setup went: once the worktree setup exits, its Setup session reads failed or done in `mesa sessions` and on the Board, instead of working while its shell stays open.
- Vault capture saves fewer repeats: a capture now searches with other words, and across the whole vault when a session talks about another project, so it no longer saves a decision the vault already holds, one the session saved itself, or one another session made, and a capture whose answer writes an empty field as null no longer fails.
- Vault capture updates its own notes: when a session changes a decision or note it captured earlier, the next capture replaces that note instead of adding a second one beside it under a new title.
- Note names in the vault: a note or decision with a long title is now named after its title cut at a whole word, so a file name no longer ends mid-word.
- Agents run the right `mesa`: a session's agent now reaches the Mesa that started it, even when another `mesa` comes first on your PATH, such as a dev build beside the app or an older CLI.
- A worker row in a coordinator's sidebar card now shows what the worker reported: a check once it reports done, even while its agent stays open. A coordinator's progress line goes once all its tasks have settled, and a failed setup shows as a warning icon beside the row's time only while the worker has not settled.
- Worktree sizes no longer stall: a worktree too large to measure within a minute waits 10 minutes before Mesa tries again, instead of slowing every Worktrees list.

## 0.3.12 - 2026-11-02

### Changed

- A session started on a ticket works on a branch that reads like its name: the ticket's key, then its title's words, such as har-219-berth-schedule-export, instead of the key alone. `mesa open --from <ticket> --worktree` names it the same way. (#872)

### Fixed

- A message Mesa types into a session sends on its own again: a zero-width space, a bidi mark or a stray control character in it made Claude Code hold the message with "Removed 1 invisible character" until someone pressed Enter. Mesa now leaves those characters out. (#872)

## 0.3.11 - 2026-10-27

### Added

- Resizable file list in diffs: drag the edge between the changed files and the diff, in a session's Diff or a pull request's Files tab, to see long names in full. Mesa keeps the width for both, the diff always keeps room beside it, and a double-click puts the default back. (#868)

## 0.3.10 - 2026-10-27

### Added

- Folder tree in diffs: a session's Diff and a pull request's Files tab list the changed files in their folders, each folder collapsible, with a toggle back to the flat list that Mesa remembers. (#866)

### Fixed

- Notifications name the session: a finished turn or a question says the session's name in the macOS notice and the Inbox, not its id. (#863)
- The Remove dialog no longer offers to delete a worktree a newer session took over, such as a later review round's: it says the worktree stays, with its branch. (#865)
- Reviewing a pull request again after its author force-pushed works: the review worktree moves to the new head instead of reporting commits to push, and removing an older review round keeps the worktree the newer round now uses, and says so. (#864)

## 0.3.9 - 2026-10-26

### Added

- Unread sessions: a session that finishes while you are not looking at it turns green with a bold title in the Sessions tab, and a banner with a sound tells you, until you open it. Mark any session unread to come back to it later from its menu, with Cmd+Shift+U, or with `mesa unread`. (#859)

### Changed

- The Reviews list keeps itself current: it reads your pull requests again every 15 minutes, and when you come back to Mesa after two minutes away, so there is no need to press refresh. (#859)

### Fixed

- Sessions a shutdown or restart closed now come back on their own when you open Mesa, instead of waiting in Recoverable, and Recoverable says Restoring... until they are back. (#859)

## 0.3.8 - 2026-10-22

### Added

- Sessions come back after a restart: when Mesa opens, the sessions a reboot closed reopen on their own with their names, and the Recoverable heading has Restore all for the rest, also `mesa resume --all`. (#853)

## 0.3.7 - 2026-10-16

### Added

- Session order in each project: drag a session card up or down within its project in the Sessions tab, or press Option+Up or Option+Down on it, and Mesa keeps that order after a restart. (#849)

## 0.3.6 - 2026-10-15

### Added

- Archived sessions in the app: the Sessions tab has an Archived section at the bottom, with its count, listing each archived session by title, project and when it was archived. Unarchive brings a session back live in its project, resumed, and Delete permanently removes it; archiving a session shows a toast with Undo, which does the same as Unarchive. `mesa sessions --archived` lists them, and `mesa unarchive --resume` resumes one. (#846)

### Changed

- Vault capture saves a session's decisions as it goes, at the end of a turn once 20 minutes and 10 messages have passed since the last capture, so archiving or deleting a session is instant and never waits on a capture. (#845)

## 0.3.5 - 2026-10-15

### Fixed

- PR reviews on Bitbucket work with the new ssh host: a project whose remote is `git@ssh.bitbucket.org:...`, the address Bitbucket asks every ssh remote to use from November 12, 2026, is now found as a Bitbucket project, so review drafts post again. (#841)

## 0.3.4 - 2026-10-15

### Added

- Mesa counts installs anonymously: once a day it sends a random install ID with its version and update channel, and nothing about your work or how you use it. Turn it off in Settings > General > Updates or with `mesa installs off`, which also erases it. (#839)

### Fixed

- Impact reads true for vault notes: a session gets each note's advice once, a note brought in again is one Moment, and an agent reading the note any way counts as opening it. A Moment still waiting on its outcome shows nothing, and Not right appears when you hover or focus a row. (#835)
- Re-reviewing a PR whose author pushed since your finished review starts the next round on the new head, instead of reopening the old review session on the old code. The finished session is stopped; a review that is still working, or one already on the newest head, is opened as before. (#832)
- A PR in the Reviews list says Reviewing only while its review agent is working or asking you something, so a finished review whose session stays open shows Updated again when the author pushes or replies. The PR page's "running" follows the same rule. (#830)
- Dropping a file on a session's terminal types its path again: in 0.3.3 the drop never reached the terminal, so nothing happened. (#831)
- Cost shows again for Claude Code usage routed globally, which it had marked n/a since Claude Code began reporting `global` inference, and Claude Haiku 5.5 has its list price. Usage days, Today and cost alerts now follow your local calendar day, so an evening session no longer lands on tomorrow. (#833)

## 0.3.3 - 2026-10-14

### Added

- Drop files on a session's terminal: dragging a screenshot or any file from Finder onto it types its path, and Claude Code attaches an image as it does in a terminal app. (#827)

### Fixed

- A session whose agent moves into a worktree mid-conversation now follows it: the board, the Diff panel and resuming use that worktree, instead of the folder the session started in. (#826)
- The Diff panel names the branch its changes come from as soon as it opens, the board follows a session into or out of a worktree while it works instead of after its turn, and a session that leaves the worktree it entered goes back to its own folder. (#828)

## 0.3.2 - 2026-10-14

### Added

- Pick what a session's Diff compares with: the base beside the branch name is now a menu of the checkout's remote and local branches, and `mesa diff --base <ref>` does the same. A session whose agent moved to its own branch now compares with the project's default branch, not the branch its worktree started from. (#824)

### Changed

- A review session now just runs /code-review on the pull request, the same review you get by asking for one, and adds what it finds as draft comments only you can see (or posts them with Post now). Inside a session, `mesa prs draft`, `publish` and `verdict` take the PR number alone. (#824)

## 0.3.1 - 2026-10-14

### Added

- Diffs in a pull request's Files tab: opening it lists the changed files and shows each one's diff, inline or side by side, as the session changes panel does, and `mesa prs diff` prints the same patch. (#822)

### Changed

- Following a board, list, repo or view now shows everyone's tickets at first: Only mine starts off, so turn it on to see just the tickets assigned to you. (#822)
- Searching for a Jira board or saved filter to follow now searches as you type, a moment after you pause, instead of waiting for Enter. (#822)
- Your comments on a pull request read as conversations: each thread is a card with its file and line, your comment and the latest reply on one rail, and its state as a colored pill and edge. (#822)
- Project names in the Reviews list stand out like they do in the Sessions list: each one has its folder in the project's color and reads in full contrast. (#822)
- Each session keeps its side panel: open Diff, Replies or Browser on one session, switch to another, and when you come back the panel is still open as you left it, on the same file and scroll. (#822)
- Assign to me is a check beside a ticket's start buttons, always in view, instead of only under Options; it keeps the project's choice for the next ticket as before. (#822)

### Fixed

- A project's configured worktree base now decides what its diff and recycle compare against, even when the clone's remembered default branch on origin is out of date. (#822)
- A new session gets its name from your first message right away, while its first turn is still working, instead of only after that turn ends. (#822)

## 0.3.0 - 2026-10-14

### Added

- Add your vault to Obsidian from Mesa: when Obsidian does not know Mesa's vault yet, Open in Obsidian shows a short guide that copies the vault's path and opens Obsidian's vault manager, then opens the note once you are done. (#810)
- Not right on Impact: mark any moment Mesa got wrong, from its row or with `mesa impact mark`, and it drops out of the summary; Impact also says when the agent opened a note Mesa brought into its prompt, or never did. (#804)
- Impact shows what Mesa decided and kept for you and what happened next: a one-sentence summary, then each session's moments (a question the rules missed, a vault note brought into a prompt, a risky command stopped, notes kept), who decided and how sure, and what the rules alone would have said. Open it from the title bar beside Cost and Help, a project's Impact tab, Mesa's part in session details, Search Mesa, or `mesa impact`; `mesa decisions log` lists every decision behind it. (#796)
- Send feedback from Mesa: Help > Send feedback, or `mesa feedback "<message>"`, sends your message privately to Mesa's maker with only your Mesa version and the screen you were on. (#815)
- Install Obsidian from Mesa: when Obsidian is missing, setup's vault step and Doctor offer an Install button that installs it with Homebrew, so a new Mac gets going without leaving the app. (#806)
- Pull request detail: open a PR from the Reviews tab to see in one sentence where it stands, your comments with the author's replies, your pending draft comments (discard any of them) and the changed files; `mesa prs draft` leaves a draft comment only you can see until you submit it on GitHub or Bitbucket. (#801)
- Safer review sessions and comment verdicts: a Claude review session is refused the direct `gh` and `twg` commands that approve, merge or post (its prompt forbids any other route), and a re-review marks each of your earlier comments as addressed, partly addressed or not addressed in Your comments. (#807)
- PR review sessions: Start review (or Re-review once the author updates) opens a session at the PR's head that leaves its findings as inline drafts only you can see, or posts them as comments when you pick Post now for that review; it never approves or requests changes. (#805)
- Reviews tab: see the GitHub and Bitbucket pull requests that need your review across every project, grouped by project or by status, with what changed since your last review; Mesa helps you install and sign in to gh or twg when a project needs it. (#797)
- Replies pane: the session's Review button is now Replies, and every code block Claude or Codex wrote in a reply shows with its own Copy button, so a drafted message or command is one click away; Comment on an open reply still sends passage feedback. (#777)
- Diff beside a session: the new Diff button next to Replies and Browser shows everything the session changed since it left its base branch, its commits, edits and new files together, with a file list you can walk with j and k and open in your editor. Drag its edge to make it wider or narrower. (#775)
- Sessions name themselves: a session you have not named gets a short name from what you asked it, such as fix-login-redirect, and one started from a ticket starts with the ticket's key, such as lc-12-tide-alarm. Each card also shows the branch its agent is working on, including a worktree the agent made itself. (#773)

### Changed

- Starting a session from a ticket now switches to that session as soon as the start finishes, with no Open session click. (#802)

### Fixed

- PR reviews: a Bitbucket PR you only commented on now moves to Updated when the author answers, review sessions call the same Mesa that started them, reviews are shorter and a re-review reads only what changed since, and the Reviews tab shows relative ages, keeps the author's news beside your drafts, and asks before discarding a draft. (#811)
- Pull requests on narrow windows: the review and Submit buttons move under the summary instead of being cut off, a pull request fills the main area, and the project tabs scroll sideways when they do not fit. The Mesa window now stops shrinking at 900 by 600. (#818)
- Alerts you can close for good: a long alert keeps its close button in view, a failure that repeats on every refresh alerts once, and a session file Mesa cannot read is listed once in Doctor instead of alerting. The notification list no longer shows "Session turn finished", whose macOS notification the Turn finished setting still controls. (#817)

## 0.2.15 - 2026-10-13

### Changed

- Projects stand out in the Sessions tab: projects with sessions come first, show their name in bold with a count, keep their header in view while you scroll, and carry their own color on the folder and on a rail beside their session cards. (#769)

### Fixed

- Delete permanently now saves the session's decisions to the vault: its Vault capture runs in the background, so the session still disappears at once. Agents also save your corrections to how they work, such as which tool to use or a convention, as soon as you give them. (#772)
- The Tickets list groups tickets by their own status, so Ready tickets sit apart from In Progress ones instead of all showing under In progress; Linear and ClickUp lists group by their status names too, and ClickUp's status icons wear its status colors. (#768)

## 0.2.14 - 2026-10-12

### Added

- Resizable sidebar: drag the workspace sidebar's right edge, or focus it and use the arrow keys, to make it between 200 and 480 pixels wide. Double-click the edge to reset it, and Mesa remembers the width across launches. (#763)

### Changed

- A loading screen at launch: Mesa shows its mark and a spinner on the app background until the first view is ready, then opens straight on onboarding, your first live session or the Board, with no empty Board or white flash in between. (#764)

### Fixed

- Follow a repo fits the window and is easier to narrow down: labels and milestones are picked from searchable lists, picked labels show with a remove mark, and Follow stays in view however many there are. Links to GitHub and other sites, such as Give Mesa access on GitHub, now open in your default browser. (#760)
- Session card buttons stay readable on hover: a card's title now stops short of its hover buttons instead of running under them. (#761)

## 0.2.13 - 2026-10-12

### Added

- ClickUp in Connections and the Context tab: connect ClickUp once, then browse its Workspaces, spaces, folders, lists and Docs in the Picker, or paste a task or Doc page link, to import ClickUp tasks (with their descriptions and comments) and Doc pages into a project's vault. (#749)
- ClickUp in the Tickets tab: a project can track its work in ClickUp, following a List, a whole Folder or Space, or a saved view, then open any task or subtask, assign it to yourself, and start a session from it. (#753)
- GitHub Issues in the Tickets tab: connect GitHub, follow a repo narrowed by labels and milestone, open an issue to read its comments, assign yourself, and start a session from it, as with Jira. A project with no tracker yet asks where it tracks work, and the gear changes it while keeping the old views for when you switch back. (#752)
- Linear in Connections and the Context tab: connect Linear once, then browse its teams, projects, issues and documents in the Picker, or paste an issue, project or document link, to import Linear issues (with their descriptions and comments), projects and documents into a project's vault. (#750)
- Linear in the Tickets tab: follow a team's current or next cycle, a project, or one of your saved views, open an issue to see its priority, cycle, estimate and comments, assign yourself, and start a session from it, as with Jira. A Linear connection made before this asks you to reconnect once the first time you assign an issue. (#754)

### Fixed

- Starting a session or importing by a ticket key: `mesa open --from` and `mesa import` take the ticket ids `mesa tickets` lists (linear:ENG-123, clickup:DOCK-112), and a bare key such as ENG-123 reads as Linear or ClickUp when Jira is not connected, instead of asking you to connect Atlassian. (#755)
- Tickets tab without an Atlassian sign-in: a project that follows Jira views now lists them with one Connect Atlassian banner, instead of staying on "Reading Jira...". (#751)

## 0.2.12 - 2026-10-11

### Added

- What's new in each version: after Mesa updates, the Notifications menu has a notice for each version installed since the last one you saw, with a count of what is new, changed and fixed that expands to the notes. `mesa whats-new` prints them too. (#745)

## 0.2.11 - 2026-10-11

### Features

- **tickets**: Start goal shows its proof (each check, the commit and the push) in the conversation, where the goal's checker can see it, and says what it tried when Blocked; Investigate defines Confirmed for bugs, spikes and stories and no longer stops on a progress summary (#743)

## 0.2.10 - 2026-10-11

### Features

- **app**: fold the session composer when it loses focus, and align its options (#738)

### Fixes

- **tickets**: the Tickets tab keeps the selected ticket when you come back, an Options change holds for every ticket after it (saved as the project's default), and Write notes first is off by default (#740)
- **app**: keep the window's size and position across updates and relaunches (#739)

## 0.2.9 - 2026-10-11

### Features

- **tickets**: start a ticket session three ways: Start session, Investigate (proves the cause or answer before any fix), or Start goal (finishes the ticket on its branch and pushes it); Codex runs `/goal` too (#732)
- **tickets**: name a ticket view when following it and rename it in Manage views, pick the Jira fields every ticket panel shows (Components, a severity, any custom field), and keep each project's picked view when you come back (#733)

### Fixes

- **sources**: read Keychain items through osascript so token refreshes stop prompting (#731)

### Breaking changes

- **tickets**: `mesa import goal --until-done` and `mesa tickets defaults --until-done` are gone: use `--as goal`. A ticket prompt that starts with `/goal` no longer starts a goal; it is added as My rules (#732)

## 0.2.8 - 2026-10-10

### Features

- **tickets**: start a ticket session in one click, with clearer options and prompts written in place (#724)
- **tickets**: start ticket sessions as /goal, held to finishing the ticket (#722)

### Fixes

- **decisions**: point agents at the Decision model when its tool is not mounted (#729)
- **app**: switch profiles in the same app, one Dock icon (#726)

## 0.2.7 - 2026-10-09

### Features

- **vault**: make the project Vault tab's overview read cleanly (#719)
- **imports**: run Picker imports in the background with progress in the Context tab (#717)

## 0.2.6 - 2026-10-09

### Features

- **app**: terminal color palettes, presets and custom colors (#714)

## 0.2.5 - 2026-10-09

### Fixes

- **tickets**: offer Reconnect when Jira refuses the board list, and fit the tab to the window (#712)

## 0.2.4 - 2026-10-09

### Features

- **tickets**: name Jira in the Tickets tab's setup, and move Vault after Files (#707)

## 0.2.3 - 2026-10-09

### Features

- **skills**: ship agent-guidelines, on by default, with a Settings switch (#705)
- **vault**: re-capture a session's newer messages, capture background sessions, and build capture input in vault/capture (#704)
- **vault**: capture session decisions at session end, and nudge agents to ask the Decision model (#697)
- **sources**: redesign the Tickets tab around a ticket panel, and assign a ticket when a session starts from it (#698)
- **sources**: a Tickets tab that lists a project's followed Jira views and starts sessions from them (#694)

### Fixes

- **sessions**: a finished turn with background work reads idle, not working (#701)
- **app**: a session's background read of a replaced notice no longer toasts (#700)
- **app**: declutter the usage dialog and show priced costs instead of Unknown (#696)

## 0.2.2 - 2026-10-09

### Features

- **app**: create, switch and manage profiles from the app (#688)

### Fixes

- **notifications**: the Inbox keeps one notice per session, its newest, raises none when a subagent finishes, and marks a session's notice read when you open it (#690)
- **sessions**: a click in empty space puts the keyboard back in the open session (#689)

## 0.2.1 - 2026-10-08

### Fixes

- **sessions**: a session starts in a project whose untracked mesa.yaml went missing, writing a minimal one back instead of failing with "no mesa.yaml" (#684)
- **projects**: right-click a project in the sidebar for the same actions as its menu: rename, pin, hide, reorder, unregister (#684)
- **projects**: unregistering the project in view opens the nearest one in the sidebar instead of Sessions (#684)
- **sessions**: a collapsed Sessions folder expands when a new session appears in it (#684)
- **app**: Review > Responses shows two lines of each response and opens its review in place under it (#684)

## 0.2.0 - 2026-10-08

### Features

- **decisions**: smarter decisions with your own Jev (TypeSafe) or CLEF (Cloudflare Workers AI) key, kept in the Keychain. With no key, sessions run exactly as before (#669, #670)
- **sessions**: Claude Code and Codex get the most relevant project notes for each prompt, and can ask for a next step or check evidence through in-session tools (#672, #673)
- **decisions**: each automatic use is turned on only after paired workflows show it makes sessions finish more often or faster: prompt advice for Jev and CLEF, Board placement for CLEF (#671, #674, #681)
- **app**: Settings > Smarter decisions connects a model in a few clicks and shows how each use performed (#670, #674)
- **app**: prompt to update Mesa's hooks when they are out of date or a key needs them (#680)
- **search**: fuzzy palette ranking and a session switcher (#668)

### Fixes

- **core**: the browser entry reaches no Node built-in, so pnpm dev loads the app (#667)

### Other

- **readme**: the all-in-one workspace and the new decision models (#676)
- **app**, **sessions**, **core**: app, CLI and core structure reorganised by domain (#663, #664, #665, #666)

## 0.1.7 - 2026-10-06

### Features

- **app**: the terminal edits the line like macOS terminals: Cmd+Left/Right jump to its start or end, Cmd+Backspace deletes it, Option+Left/Right move by word (#661)
- **app**: Shift+Enter inserts a newline by default (#657)

### Fixes

- **app**: switching sessions puts the keyboard in the new session's terminal (#653)
- **app**: sidebar sessions stay in the order they were opened (#655)
- **app**: no beep on Cmd+C after a drag copies from the terminal (#659)

## 0.1.6 - 2026-10-06

### Features

- **sessions**: a session's state files recover from a crash: a lock left by a dead process is taken over, and a retried write keeps one receipt (#640, #642, #644)

### Fixes

- **sessions**: tmux windows, worktrees and file writes recover from a crash midway (#646)
- **sessions**: one resume per conversation, even when started twice (#645)
- **sessions**: a new session's terminal shows its own window (#635)
- **agents**: read Claude transcripts and settings from CLAUDE_CONFIG_DIR (#636)
- **usage**: agent labels and usage types come from core, the same in the CLI and the app (#600)

### Breaking changes

- **instructions**: agent instruction files moved from rules to instructions: `mesa rules` is now `mesa instructions list|read|write`, and the app's Rules tab is Instructions. `mesa rules` exits with a pointer to the new name (#601, #637)

### Other

- **release**: one update installer, through the app (#602)
- **core**: dependency injection cleanup: the command runner carries an injected environment, and modules take only what they use (#649, #650)

## 0.1.5 - 2026-10-05

### Features

- **app**: a new first run that goes from choosing a vault to a running session: pick an Obsidian vault or create one, install what sessions need, choose your projects, and start your first session (#588)
- **doctor**: install a missing tmux, Claude Code or Codex from the app with one click, through Homebrew (#587)

### Fixes

- **app**: show expected absences as empty states instead of error banners, and lay out the vault when the profile is created (#584)
- **app**: drop confirmation banners the screen already shows (#583)
- **sessions**: scroll a session's terminal one line per row of wheel travel (#579, #580)

## 0.1.4 - 2026-10-05

### Features

- **app**: fill the context ring on its own and open context use on click (#570)

### Fixes

- **vault**: describe the vault read tools as on-demand, not first (#574)
- **app**: focus the agent's terminal when a session opens or is selected (#573)
- **sessions**: show the name a session got in Claude Code instead of its id (#568)

## 0.1.3 - 2026-10-05

### Features

- **app**: sort projects by name by default, remember the sort, never reorder on select (#564)

### Fixes

- **sessions**: widen Find from sessions, one scroll, readable running session names (#565)
- **app**: drop Faro and decisions from the tour (#563)

### Other

- **docs**: say in the README that features ship only if they beat plain agents (#556)
- **spikes**: audit transcripts for knowledge lost between sessions (#557)

## 0.1.2 - 2026-10-05

### Features

- **app**: honest roles and keyboard multi-select in the Sessions tab (#512) (#550)
- **app**: explain or adopt running sessions discovery cannot tick (#510) (#549)
- **app**: show sessions where a project is additional on that project's views (#548)
- **app**: show first-run discovery before the tour (#546)
- **release**: write release notes and CHANGELOG from typed PR titles (#518)

### Fixes

- **sessions**: quality pass over P13 (#537) (#553)
- **sessions**: cut the bytes mesa discover reads, scan once per Add to Mesa run (#551)
- **sessions**: one partial-failure exit for bulk commands, adopt worktree conversations under their project (#547)
- **sessions**: start Codex --with sessions with the workspace-write sandbox (#515) (#544)
- **sessions**: check every repo for git blockers before rm across projects (#543)

### Performance

- **sessions**: read a Claude Code name from the last 1 MiB of its transcript (#513) (#542)

### Other

- **readme**: describe P13 multi-project and discovery changes (#552)
- **sessions**: move new-session record creation out of launch.ts (#545)
- **readme**: drop Faro, add discovery, multi-project sessions and bulk archive (#519)

## 0.1.1 - 2026-10-04

### Features

- **sessions**: list native projects and recent conversations machine-wide (#502)
- **sessions**: select several sidebar sessions and archive them together (#503)
- **sessions**: start one session across several projects with `mesa open --with` (#504)
- **sessions**: offer discovery on first run and adopt recent sessions in bulk (#505)
- **sessions**: queue, fork and remove sessions across several projects (#506)
- **sessions**: count additional projects in the board, pull requests, goals and search (#507)
- **app**: start a session from the empty composer without a first message (#493)

### Fixes

- **sessions**: refuse a `/goal` goal where the agent cannot run `/goal` (#501)

### Other

- **decisions**: decide with rules only by default, dropping the slower model adapter (#491)
- **sessions**: clean up the multi-project and discovery code (#516)
- **docs**: lead the README with what Mesa gives you (#483)
- **docs**: explain what Faro gives you and link its docs (#486)

## 0.1.0 - 2026-10-03

First stable release. See [Mesa 0.1.0](https://github.com/guillezorrilla/mesa/releases/tag/v0.1.0).
