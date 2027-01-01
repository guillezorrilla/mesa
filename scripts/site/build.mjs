import {
  animalHead,
  animalPalette,
} from '../../apps/desktop/src/features/bots/avatar/animalArt.ts';
import { features } from './features.mjs';
import {
  beta,
  download,
  htmlEscape,
  md,
  page,
  phones,
  read,
  screen,
  url,
  write,
} from './layout.mjs';
import './docs.mjs';
// Published releases are refreshed independently by pnpm site:releases.
import { demo, icon, walkthrough } from './media.mjs';
import { bots, catalogue, directory, enterprise, heading, icons, thread } from './showcase.mjs';

const getMac = `<a class="button" href="${download}Mesa_universal.dmg"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 2v13m-6-6 6 6 6-6M4 15v6h16v-6"/></svg>Download for Mac</a>`;
const fox = animalHead('fox')
  .flatMap((row, y) =>
    [...row].map((color, x) =>
      color === '.'
        ? ''
        : `<rect x="${x}" y="${y}" width="1" height="1" fill="${animalPalette('fox')[color]}"/>`,
    ),
  )
  .join('');
write(
  '/img/scout.svg',
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" shape-rendering="crispEdges"><title>Scout</title>${fox}</svg>`,
);

const tour = ['bots', 'logs', 'api', 'chat', 'reviews', 'sessions'].map((id) =>
  features.find((f) => f.id === id),
);
const title = 'Your coding agents in Slack.';
const intro = 'Give a bot a task. Review the work on your Mac.';
const questions = [
  [
    'Do I need a Mesa account?',
    'No. Mesa is free. Bring a signed-in coding agent. Your provider charges for its use, and cloud machines have their own costs.',
  ],
  [
    'What can a bot read in Slack?',
    'It receives messages that mention your Slack app. Include the context in the mention. Only people you allow can ask your bot.',
  ],
  [
    'Can I use Mesa without Slack?',
    'Yes. Start a session or ask a bot in Mesa. You can also use a schedule, a ticket or a pull request to start work.',
  ],
  [
    'Where does my code go?',
    'Sessions run on your Mac or a Linux host you choose. Your coding agent uses its provider as usual. The vault lives in local Markdown files. Review the <a href="/privacy">privacy policy</a> before connecting services.',
  ],
  [
    'Will a bot work with my laptop closed?',
    'A bot on your Mac needs it awake. Run it on a <a href="/features/machines">Linux machine</a> to keep it working when the Mac sleeps.',
  ],
];
page(
  '/',
  title,
  intro,
  `<section id="top" class="hero"><div class="wrap">
<h1>Your coding agents<br>in Slack.</h1><p>${intro}</p>
<div class="actions">${getMac}<a class="button ghost" href="/docs">${icon('BookOpen')}Read the docs</a></div>
</div></section>
<section class="tour wrap" aria-label="Product tour">
<div class="switches">${tour.map((f, i) => `<button type="button" aria-pressed="${i === 0}" aria-controls="tour-${f.id}">${i === 0 ? '<img src="/img/scout.svg" width="20" height="20" alt="">' : icon(icons[f.id])}${f.name}</button>`).join('')}</div>
${tour.map((f, i) => `<figure id="tour-${f.id}" ${i ? 'hidden' : ''}>${['bots', 'logs'].includes(f.id) ? demo(f.shot, !i) : screen(f.shot)}<figcaption>${f.title} <a href="${url(f.id)}">Explore ${f.name}</a></figcaption></figure>`).join('')}</section>
<div class="wrap">
<div class="platforms"><a href="#watch">${icon('ChartNoAxesCombined')} Follow the fix</a><span>Free for macOS 14+</span><a href="/download#linux">Linux CLI</a><a href="/download#iphone">iPhone beta</a></div>
<section id="bots" class="story"><div><h2>One mention starts the investigation.</h2>
<p>Scout checks the logs and finds 412 failed requests. A deploy dropped the zero from a station code. The fix depends on a decision the team made months ago.</p>
<a href="/docs/bots#connect-slack">Connect a bot to Slack</a></div>
${thread}</section>
<section class="demo"><h2>From a failed request to a fix.</h2><p class="lede">Compare the error groups, inspect the stack trace and send the evidence to Claude Code, Codex or Antigravity in the right project.</p>${walkthrough('logs')}<a href="/features/logs">Explore Cloud logs</a></section>
<section id="new" class="demo"><h2>New in Mesa 1.9.</h2><p class="lede">API Studio arrives, and the Tasks board follows your tracker. Mesa also shows what an agent says and does in Chat while it works, and lets you fix a bot's finding in a session of your own. <a href="/changelog">Read the changelog</a></p><div class="gallery">${[
    [
      'api',
      'api',
      'API Studio',
      'Import your Postman collections, test a request and start the fix where the code lives. In beta.',
    ],
    [
      'taskboard',
      'tickets',
      'A board like your tracker',
      'Tasks shows the columns your team set up in Jira, Linear or ClickUp. Group by epic and keep them.',
    ],
  ]
    .map(
      ([shot, id, name, text]) =>
        `<article>${screen(shot)}<h3><a href="${url(id)}">${icon(icons[id], 22)}${name}</a></h3><p>${text}</p></article>`,
    )
    .join('')}</div></section>
<section id="memory" class="story reverse"><div><h2>Every agent remembers your project.</h2>
<p>Your team saved the reason station IDs must stay stable. Claude Code can use it today. Codex can pick it up tomorrow. The notes are Markdown files you own.</p><a href="/features/vault">Explore project memory</a></div>${screen('vault')}</section>
<section id="iphone" class="story"><div><h2>Your turn, wherever you are.</h2><p>Check the patch on your iPhone. Answer a permission request, leave a note on a line or see how much of your plan remains. The work stays on your Mac.</p><a href="/features/iphone">Meet Mesa for iPhone</a></div>${phones}</section>
<section class="directory" id="features"><h2>Inside Mesa</h2><div class="catalogue">${catalogue}</div></section>
<section id="faq" class="faq"><h2>Questions</h2><div>${questions.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join('')}</div></section>
<section id="download" class="close"><h2>Give Scout a first job.</h2>${getMac}</section></div>`,
);

directory();
bots();
enterprise();
for (const f of features) {
  if (['enterprise', 'bots'].includes(f.id)) continue;
  const guide = '/docs/' + f.id;
  const workflow =
    f.guide ??
    read('docs/cloud-logs.md')
      .split('## Where actions moved')[0]
      .replace(/^# .*\n/, '## Find the failure\n');
  const details = workflow
    .split(/^## /m)
    .filter((part) => part.trim())
    .map((part) => {
      const [heading, ...body] = part.trim().split('\n');
      return `<section><h2>${htmlEscape(heading)}</h2>${md.render(body.join('\n').trim().split('\n\n')[0])}</section>`;
    })
    .join('');
  page(
    url(f.id),
    f.name,
    f.intro,
    heading(
      f.title,
      f.intro,
      `<div class="actions"><a class="button" href="${guide}">Read the guide</a><a href="/download">Get Mesa</a></div>`,
    ) +
      `<div class="wrap feature">${f.id === 'logs' ? walkthrough('logs') : screen(f.shot, true)}<div class="steps prose">${details}</div><div class="actions"><a href="${guide}">${f.name} documentation</a><a href="/features">All features</a></div></div>`,
  );
}

page(
  '/download',
  'Download',
  'Get the Mac app, Linux CLI or iPhone beta.',
  heading('Download Mesa', 'Use your existing coding agent subscription. No Mesa account needed.') +
    `<div class="wrap prose downloads"><section><h2>macOS</h2><p>One universal installer for Apple silicon and Intel. Requires macOS 14 or later. Open the disk image and drag Mesa to Applications.</p>${getMac}<p><a href="/docs">Set up your first project</a></p></section>
<section id="linux"><h2>Linux CLI</h2><p>For Ubuntu 22.04 or later on x86-64 or arm64. Download and inspect the installer, then run it on your Linux host.</p>
<a href="${download}install.sh">Download install.sh</a><pre><code>sh install.sh
mesa doctor</code></pre><a href="/docs/machines">Connect from a Mac</a></section>
<section id="iphone"><h2>iPhone</h2><p>Join the private TestFlight beta. Once invited, pair with an awake Mac in Settings &gt; Phone.</p><a href="${beta}">Request an invitation</a></section></div>`,
);
