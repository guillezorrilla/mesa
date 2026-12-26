import { features } from './features.mjs';
import { htmlEscape, md, page, read, screen, write } from './layout.mjs';

const article = (name) =>
  read('docs/' + name + '.md')
    .replace(/^# .*\n/, '')
    .trim();
const basics = `## Install Mesa

[Download Mesa for macOS](/download), open the disk image and drag Mesa to Applications. Use macOS 14 or later. Sign in to Claude Code, Codex or Antigravity CLI on the same Mac.

Open Mesa and follow setup. Choose a folder for your Markdown vault, install tmux if needed and review the session hooks. Obsidian is optional. Add a local repository as a project.

## Run your first session

1. Select the project in the sidebar and start a session. Choose an agent you have signed in to.
2. Try **Find the test that covers login. Explain what it checks before editing anything.**
3. Open Chat to inspect the reply and the commands behind it. If the agent asks for permission, read the command before allowing it.
4. Save a decision about the project in [the vault](/docs/vault). Open a new session and ask it to find that note.

## Add a bot

Open **Bots**, choose **+** and give your bot one job. Try **Summarize the failing checks on this project's open pull requests.** Ask it in Mesa first. Then [connect Slack](/docs/bots#connect-slack) to ask in a channel.

## Use the command line

The Mac app includes the same CLI it uses for every action. To put it on your PATH if you use ~/.local/bin, run the following in Terminal.

    mkdir -p ~/.local/bin
    ln -s /Applications/Mesa.app/Contents/MacOS/mesa ~/.local/bin/mesa
    mesa doctor
    mesa sessions --json

On Linux, [install the CLI](/download#linux) on the machine where you want the work to run.`;

const troubleshoot = `## An agent is missing

Run **mesa doctor** and **mesa agents**. Sign in to the missing agent, then check that Mesa can find its executable. If a managed Mac hides an agent, review **Settings > Organization**.

## A bot did not answer

Open its Home chat. Check for a pending approval, pause or weekly budget limit. For Slack, run **mesa slack status**. Verify the app is in the channel and the sender is allowed. Mention the app followed by the bot name. A busy bot waits until it is idle.

## A scheduled run did not start

Open **Automations** and check whether background runs are on. Select the rule, look at the latest run and check **Needs you**. Installing a rule alone does not start the scheduler.

## A session is missing

Check the active profile, project and machine, then Archived. Run **mesa sessions --json**. Use **mesa discover** to find recent conversations started outside Mesa.

## The phone cannot reach the Mac

Wake the paired Mac and check its network. Run **mesa phone status** on that Mac. Check **Settings > Phone** before pairing again.

## Still stuck?

Email [support@mesaai.dev](mailto:support@mesaai.dev) with your Mesa version, the action and what you saw. Remove private project data and credentials before sending any output.`;

const terms = {
  Agent: 'Claude Code, Codex or Antigravity CLI running with your own sign-in.',
  Bot: 'A named agent with its own ongoing chat, goals, workers and memory.',
  Advisor: 'A bot that checks plans and answers questions for other bots and sessions.',
  Session:
    'One conversation or terminal on a machine. You can leave it running, return to it or pass the work to another agent.',
  Worktree:
    'A separate checkout of a Git repository. Use one per session to keep parallel edits apart.',
  Worker: 'A child session that handles part of a job and reports its result to the coordinator.',
  'Task graph':
    'A plan that records tasks and what each task must wait for. It survives a change of session.',
  'Decision gate': 'A choice that pauses a task until a person answers.',
  Handoff:
    'A fresh session that continues a goal using a note about what is verified and what remains.',
  Vault: 'The Markdown folder where a profile keeps project notes, decisions and summaries.',
  Guardrail: 'A check before an action. It can allow the action, ask for confirmation or block it.',
  Machine: 'A Linux host with its own agents, sign-ins and vault, managed over SSH from the Mac.',
};
const context = read('CONTEXT.md').split(/^## /m);
const concepts = Object.entries(terms)
  .map(([term, definition]) => {
    const entry = context.find((part) => part.startsWith(term + '\n'));
    if (!entry) throw Error('Unknown concept ' + term);
    return '## ' + term + '\n\n' + definition;
  })
  .join('\n\n');
const cli = read('rust/mesa-cli/tests/cases/help-agent-all.stdout')
  .replace(/^# .*\n/, '')
  .trim();
const company = ['company-setup', 'company-people', 'company-sign-in', 'audit-log'].map(
  (id, i) => ({
    id,
    name: ['Company setup', 'On a work Mac', 'Work sign-in', 'Audit log'][i],
    guide: article(id)
      .replace(/\[([^\]]+)\]\((?:adr|spikes)\/[^)]+\)/g, '$1')
      .replace('broker.md#a-broker-of-your-own', '/docs/enterprise#set-the-limits')
      .replace(/\]\(([\w-]+)\.md\)/g, '](/docs/$1)'),
  }),
);
const guides = features.map((f) => {
  let guide = f.guide;
  if (f.id === 'logs') guide = article('cloud-logs');
  if (f.id === 'chat')
    guide +=
      '\n\n## Search and navigate\n\n' + article('chat-reading').split('## Guided check')[0].trim();
  if (f.id === 'automations') guide += '\n\n## CLI rules\n\n' + article('automations');
  return { ...f, guide: f.intro + '\n\n' + guide };
});
const groups = [
  [
    'Getting started',
    [
      { id: 'start', name: 'Quick start', guide: basics },
      { id: 'concepts', name: 'Key concepts', guide: concepts },
    ],
  ],
  ['Using Mesa', guides.filter((f) => f.id !== 'enterprise')],
  ['For teams', [guides.find((f) => f.id === 'enterprise'), ...company]],
  [
    'Reference',
    [
      { id: 'cli', name: 'CLI reference', guide: cli },
      { id: 'troubleshooting', name: 'Troubleshooting', guide: troubleshoot },
      {
        id: 'privacy',
        name: 'Privacy',
        guide: `## Check what stays local

Your Mac keeps your [sessions and vault](/privacy#mac). A session on a Linux machine runs on that host. Your agent sends context to its provider. Review [connected services](/privacy#others) before letting an agent read a repository or query logs.

## Check what you share

Review the contents before sharing a session. Anyone with the link can read what you included. See [how the Broker handles shared sessions](/privacy#service) and [how iPhone pairing works](/privacy#iphone).

## Review company settings

On a managed Mac, check **Settings > Organization** for enforced settings. Read [what a company can see](/privacy#company) and the [full privacy policy](/privacy).`,
      },
    ],
  ],
];
const docs = groups.flatMap(([, items]) => items);
const path = (id) => (id === 'start' ? '/docs' : '/docs/' + id);
const slug = (text) =>
  text
    .toLowerCase()
    .replaceAll("'", '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
const index = [];
function render(doc) {
  const { id, name, guide } = doc;
  const toc = [];
  const tokens = md.parse(guide, {});
  let current = { title: name, href: path(id), text: '' };
  index.push(current);
  const ids = new Set();
  for (const [i, token] of tokens.entries()) {
    if (token.type === 'heading_open' && ['h2', 'h3'].includes(token.tag)) {
      const text = tokens[i + 1].content.replaceAll('`', '');
      const label = id === 'cli' ? text.split(/ [<[]/)[0] : text;
      let key = slug(label);
      while (ids.has(key)) key += '-2';
      ids.add(key);
      token.attrSet('id', key);
      if (token.tag === 'h2') toc.push(`<a href="#${key}">${htmlEscape(label)}</a>`);
      current = { title: name + ' / ' + label, href: path(id) + '#' + key, text: '' };
      index.push(current);
    }
    if (token.type === 'inline' || token.type === 'code_block' || token.type === 'fence')
      current.text += token.content + ' ';
  }
  return { html: md.renderer.render(tokens, md.options, {}), toc: toc.join('') };
}
const pager = (doc, label) =>
  doc ? `<a href="${path(doc.id)}"><small>${label}</small>${doc.name}</a>` : '<span></span>';
for (const [i, doc] of docs.entries()) {
  const { id, name, guide, shot } = doc;
  const raw = '/docs/' + id + '.md';
  write(raw, '# ' + name + '\n\n' + guide);
  const { toc, html } = render(doc);
  const content =
    id === 'chat'
      ? html.replace('<h2 id="keep-your-place">', screen('queue') + '<h2 id="keep-your-place">')
      : html;
  const links = groups
    .map(
      ([group, items]) =>
        `<b>${group}</b>${items.map((d) => `<a href="${path(d.id)}" ${d === doc ? 'aria-current="page"' : ''}>${d.name}</a>`).join('')}`,
    )
    .join('');
  page(
    path(id),
    name + ' - Docs',
    doc.intro ?? 'Mesa documentation for ' + name + '.',
    `<div class="docs">
<aside><div class="search"><label><input type="search" placeholder="Search docs" aria-label="Search docs" autocomplete="off" aria-controls="results"><kbd>⌘ K</kbd></label>
<div id="results" hidden></div></div>
<button type="button" id="browse" aria-expanded="false" aria-controls="chapters">Browse docs</button>
<nav id="chapters" aria-label="Documentation">${links}</nav></aside>
<article class="prose"><div class="tools"><a href="${raw}">Raw Markdown</a><button type="button" data-copy="${raw}">Copy Markdown</button></div>
<h1>${name}</h1>${screen(shot)}${content}
<nav class="pager" aria-label="More guides">${pager(docs[i - 1], 'Previous')}${pager(docs[i + 1], 'Next')}</nav></article>
<nav class="outline" aria-label="On this page"><b>On this page</b>${toc}</nav></div>`,
  );
}
write(
  '/docs/search.json',
  JSON.stringify(
    index
      .filter((item) => item.text.trim())
      .map((item) => ({ ...item, text: item.text.replace(/\s+/g, ' ').trim() })),
    null,
    2,
  ),
);
