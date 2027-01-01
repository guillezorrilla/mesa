import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname } from 'node:path';
import { features } from './features.mjs';
import { icon } from './media.mjs';

export const read = (path) => readFileSync(path, 'utf8');
// Use the Markdown renderer already installed for the phone app.
const MarkdownIt = createRequire(new URL('../../apps/mobile/package.json', import.meta.url))(
  'markdown-it',
);
export const md = new MarkdownIt();
export const htmlEscape = md.utils.escapeHtml;
export const download = 'https://github.com/guillezorrilla/mesa/releases/latest/download/';
export const beta = 'https://forms.gle/NT6UXQe61MiSM7P26';
export const url = (id) => (['enterprise', 'bots'].includes(id) ? '/' + id : '/features/' + id);
export function write(path, content) {
  const file = 'site' + path;
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, content.trim().replace(/[ \t]+$/gm, '') + '\n');
}

const brand =
  '<a class="logo" href="/"><img src="/img/mark.png" width="31" height="31" alt="">Mesa</a>';
const nav =
  '<a href="/bots">Bots</a><a href="/features">Features</a><a href="/docs">Docs</a><a href="/changelog">Changelog</a><a href="/enterprise">Enterprise</a>';
const footer = `<footer class="wrap"><div>${brand}<p>For Mac, Linux and iPhone</p></div>
<nav aria-label="Product"><b>Product</b>${features
  .slice(0, 5)
  .map((f) => `<a href="${url(f.id)}">${f.name}</a>`)
  .join('')}<a href="/features">All features</a></nav>
<nav aria-label="Resources"><b>Resources</b><a href="/docs">Documentation</a><a href="/docs/cli">CLI reference</a><a href="/docs/troubleshooting">Troubleshooting</a><a href="/changelog">Changelog</a><a href="/download">Download</a></nav>
<nav aria-label="Company"><b>Company</b><a href="/enterprise">Enterprise</a><a href="/privacy">Privacy</a><a href="mailto:support@mesaai.dev">Contact support</a></nav></footer>`;

export function page(path, title, description, body) {
  const canonical = 'https://mesaai.dev' + path;
  write(
    (path === '/' ? '/index' : path) + '.html',
    `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${htmlEscape(title)} | Mesa</title>
<meta name="description" content="${htmlEscape(description)}">
<link rel="canonical" href="${canonical}">
<link rel="icon" href="/img/mark.png">
<meta name="theme-color" content="#08090b">
<meta property="og:type" content="website">
<meta property="og:url" content="${canonical}">
<meta property="og:title" content="${htmlEscape(title)} | Mesa">
<meta property="og:description" content="${htmlEscape(description)}">
<meta property="og:image" content="https://mesaai.dev/img/og.jpg">
<meta name="twitter:card" content="summary_large_image">
<link rel="stylesheet" href="/style.css">
<script defer src="/main.js"></script>
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
<header class="nav"><div class="wrap">${brand}
<button type="button" id="menu" aria-expanded="false" aria-controls="links">Menu</button>
<nav id="links" aria-label="Main">${nav.replace(`href="/${path.split('/')[1]}"`, `aria-current="page" href="/${path.split('/')[1]}"`)}</nav>
<a class="repo" href="https://github.com/guillezorrilla/mesa">GitHub ${icon('ArrowUpRight', 16)}</a>
<a class="button small" href="/download">Download</a></div></header>
<main id="content">${body}</main>
${footer}
</body></html>`,
  );
}

export const alt = {
  agents: 'Coding Agents settings with permission choices for headless runs.',
  organization: 'Resume company setup for Lantern Cove in Settings under Organization.',
  welcome:
    "Mesa shows Lantern Cove's rules, which work the audit log records and what it leaves out.",
  library: 'The Company library panel for joining or starting a private library.',
  notifications: 'Notification Center and session event settings.',
  editor: 'Files settings for opening files and configuring the editor.',
  models: 'Smarter decisions shows the available decision models.',
  worktrees: 'Git and worktree settings, including the automatic cleanup interval.',
  goals: 'Scout tracks days without missing forecasts, with milestones and reports.',
  schedule: "Heartbeat and daily, weekly and monthly check-ins in the bot's Schedule.",
  connectors: 'Connectors shows Slack and the Connect action.',
  steps: 'The expanded steps show the files Scout read and the command it ran.',
  fix: 'Fix in session asks which project should receive the selected error and its samples.',
  slack: 'Connect Slack walks through creating a Slack app and inviting it to a channel.',
  machines: 'Machines settings with two SSH hosts and controls to open a host or add another.',
  bots: 'Scout reports 24 passing tests and asks whether to open a pull request. Its Home panel lists the next steps and weekly spend.',
  chat: "Chat search highlights the forecast question and matching replies beside Scout's work list.",
  logs: 'Cloud logs groups 412 missing station errors and shows the stack, first and last occurrence, and Fix in session.',
  queue: 'Session actions lists a queued follow-up and explains when it will reach the agent.',
  office: 'Eight sessions in the pixel Office, each at a desk in one of three project rooms.',
  automations: 'A morning briefing awaits approval next to the rule and its run history.',
  ticket: 'A Jira ticket about station IDs opens beside Tasks, with Start session available.',
  api: 'API Studio sends a forecast request for station LC-04. All four checks pass on the JSON response below.',
  taskboard:
    'The Tasks board keeps the five columns of a Jira board, with a row of cards for each epic.',
  reviews: 'Pull requests waiting for review, with checks, changed lines and review actions.',
  proof:
    'Impact shows when the station ID decision reached a session and when a question got an answer.',
  vault:
    'The Vault search for station opens the decision to keep leading zeros and the reason behind it.',
  usage: 'Usage shows plan limits for Claude Code and Codex and daily costs by model.',
  share: 'The share preview shows included turns, the optional diff and the seven-day expiry.',
  enterprise: 'The company guide shows the allowed agents and approval rules for Lantern Cove.',
};
export const phones = `<div class="phones"><img loading="lazy" src="/img/phone-agents-dark.webp" alt="iPhone Agents grouped by who needs you, who is working and who is done"><img loading="lazy" src="/img/phone-usage-dark.webp" alt="iPhone Usage with cost and plan limits for Claude Code and Codex"></div>`;
export function screen(shot, priority = false) {
  if (shot === 'phone') return phones;
  if (!shot) return '';
  return `<a class="screen" href="/img/${shot}.webp" aria-label="Enlarge screenshot. ${htmlEscape(alt[shot])}"><img ${priority ? 'fetchpriority="high"' : 'loading="lazy"'} src="/img/${shot}.webp" alt="${htmlEscape(alt[shot])}"></a>`;
}
