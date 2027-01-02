import { groups } from './chapters.mjs';
import { htmlEscape, md, page, screen, write } from './layout.mjs';
import { icon, walkthrough } from './media.mjs';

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
      current.text += (token.children?.map((t) => t.content).join('') ?? token.content) + ' ';
  }
  return { html: md.renderer.render(tokens, md.options, {}), toc: toc.join('') };
}
const pictures = {
  agents: ['agents'],
  bots: ['bots', 'connectors'],
  logs: ['logs', null, 'fix'],
  slack: ['slack'],
  goals: ['goals', 'schedule'],
  'bot-work': ['bots'],
  board: [null, 'office'],
  chat: ['steps', 'queue', null, 'chat'],
  files: [null, null, 'editor'],
  worktrees: [null, 'worktrees'],
  notifications: ['notifications'],
  decisions: ['models', null, 'proof'],
  'company-people': ['welcome', 'library'],
  'company-setup': ['enterprise'],
  history: [null, 'vault'],
  drafts: ['reviews'],
  rewind: [null, 'proof', 'usage'],
  'vault-care': ['vault'],
  crew: ['office'],
  settings: ['agents'],
  vault: ['vault'],
  reviews: [null, 'reviews'],
  tickets: ['taskboard', 'ticket'],
  api: [null, 'api'],
};
const routes = [
  ['Bot', 'Connect Slack', 'slack'],
  ['Workflow', 'Run parallel sessions', 'sessions'],
  ['Files', 'Browse and edit files', 'files'],
  ['GitPullRequest', 'Review a pull request', 'reviews'],
  ['Smartphone', 'Pair an iPhone', 'iphone'],
  ['Terminal', 'Look up a command', 'cli'],
];
const shortcuts = `<div class="quick">${routes.map(([symbol, label, dest]) => `<a href="${path(dest)}">${icon(symbol, 20)}${label}</a>`).join('')}</div>`;
const sections = [
  'Rocket',
  'Bot',
  'PanelsTopLeft',
  'CodeXml',
  'BookOpen',
  'MonitorSmartphone',
  'Building2',
  'Library',
];
const commands = {
  templates: 'bots',
  lifecycle: 'queue wake sleep fork adopt',
  changes: 'diff review',
  drafts: 'prs',
  'vault-care': 'vault',
  rewind: 'rewind receipts usage',
  'code-hosts': 'code',
  start: 'doctor register open',
  agents: 'agents hooks sessions',
  projects: 'projects register unregister commands',
  profiles: 'profile backup config',
  bots: 'bots',
  slack: 'slack',
  'bot-setups': 'bots',
  'bot-work': 'bots',
  goals: 'bots',
  automations: 'automations',
  board: 'sessions grid discover adopt archive unarchive history',
  sessions: 'open resume fork swap handoff stop',
  chat: 'chat send queue prompt answer interrupt rewind',
  crew: 'worker report tasks gates merge',
  prompts: 'prompts guardrail',
  sharing: 'share',
  files: 'files',
  browser: 'browser',
  worktrees: 'worktrees',
  tickets: 'tickets',
  api: 'api',
  reviews: 'prs review git diff check',
  logs: 'logs',
  'local-logs': 'logs ports',
  vault: 'vault obsidian',
  history: 'daily map history',
  sources: 'sources import',
  skills: 'skills instructions run',
  decisions: 'decisions advisor impact receipts',
  iphone: 'phone',
  machines: 'machines',
  usage: 'usage',
  notifications: 'notifications awake',
  enterprise: 'company library',
  'company-setup': 'company',
  'company-people': 'library',
  'company-sign-in': 'sign-in sign-out',
  'audit-log': 'audit',
  settings: 'config profile',
  shortcuts: 'search',
  updates: 'update about feedback',
  troubleshooting: 'doctor diagnostics hooks',
};
const pager = (doc, label) =>
  doc ? `<a href="${path(doc.id)}"><small>${label}</small>${doc.name}</a>` : '<span></span>';
for (const [i, doc] of docs.entries()) {
  const { id, name, guide, shot } = doc;
  const raw = '/docs/' + id + '.md';
  write(raw, '# ' + name + '\n\n' + guide);
  const { toc, html } = render(doc);
  const shots = pictures[id] ?? [shot];
  const chunks = html.split(/(?=<h2 )/);
  const content = chunks
    .map((chunk, n) => {
      const image = shots[n - (html.startsWith('<h2 ') ? 0 : 1)];
      if (!image) return chunk;
      const insert = screen(image);
      return chunk.includes('</p>') ? chunk.replace('</p>', '</p>' + insert) : chunk + insert;
    })
    .join('');
  const related =
    commands[id]
      ?.split(' ')
      .map((c) => `<a href="/docs/cli#${c}">mesa ${c}</a>`)
      .join('') ?? '';
  const links = groups
    .map(([group, items], j) => {
      const active = items.includes(doc);
      return `<details ${active || (id === 'start' && j === 1) ? 'open' : ''}><summary>${icon(sections[j])}${group}${icon('ChevronDown', 15)}</summary>${items.map((d) => `<a href="${path(d.id)}" ${d === doc ? 'aria-current="page"' : ''}>${d.name}</a>`).join('')}</details>`;
    })
    .join('');
  const group = groups.find(([, items]) => items.includes(doc))[0];
  page(
    path(id),
    name + ' - Docs',
    doc.intro ?? 'Mesa documentation for ' + name + '.',
    `<div class="docs">
<aside><div class="search"><label>${icon('Search')}<input type="search" placeholder="Search docs" aria-label="Search docs" autocomplete="off" aria-controls="results"><kbd>⌘ K</kbd></label>
<div id="results" aria-live="polite" hidden></div></div>
<button type="button" id="browse" aria-expanded="false" aria-controls="chapters">Browse docs</button>
<nav id="chapters" aria-label="Documentation">${links}</nav></aside>
<article class="prose"><div class="tools"><a href="/docs">Docs</a><span>/</span><span>${group}</span><a href="${raw}">Raw Markdown</a><button type="button" data-copy="${raw}">${icon('Copy', 15)}Copy Markdown</button></div>
<h1>${id === 'start' ? 'Get started with Mesa' : name}</h1>
${id === 'start' ? '<p>Run your first coding session on your Mac, or jump straight to a task.</p>' + shortcuts : ''}
${toc ? `<details class="mobile-toc"><summary>On this page</summary><nav aria-label="Jump to section">${toc}</nav></details>` : ''}
${content}
${related ? `<div class="related"><strong>Related commands</strong>${related}</div>` : ''}
${id === 'logs' ? walkthrough('logs') : id === 'bots' ? walkthrough('bots') : ''}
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
