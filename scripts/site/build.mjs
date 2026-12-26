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

const getMac = `<a class="button" href="${download}Mesa_universal.dmg"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 2v13m-6-6 6 6 6-6M4 15v6h16v-6"/></svg>Download for Mac</a>`;
const catalogue = features
  .map((f) => `<a href="${url(f.id)}"><strong>${f.name}</strong><span>${f.title}</span></a>`)
  .join('');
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

const tour = ['bots', 'logs', 'chat', 'reviews', 'automations', 'sessions'].map((id) =>
  features.find((f) => f.id === id),
);
const title = 'Ask in Slack. Review in Mesa.';
const intro =
  'Give a bot a job in Slack. It runs Claude Code, Codex or Antigravity on your machine, remembers your project and replies in the thread.';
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
  `<section id="top" class="hero wrap">
<h1>${title}</h1><p>${intro}</p>
<div class="actions">${getMac}<a class="button ghost" href="/docs">Read the docs</a></div>
<small>Free for macOS 14+ &nbsp; · &nbsp; <a href="/download#linux">Linux CLI</a> &nbsp; · &nbsp; <a href="/download#iphone">iPhone beta</a></small>
</section>
<section class="tour wrap" aria-label="Product tour">
<div class="switches">${tour.map((f, i) => `<button type="button" aria-pressed="${i === 0}" aria-controls="tour-${f.id}">${i === 0 ? '<img src="/img/scout.svg" width="22" height="22" alt="">' : ''}${f.name}</button>`).join('')}</div>
${tour.map((f, i) => `<figure id="tour-${f.id}" ${i ? 'hidden' : ''}>${screen(f.shot, !i)}<figcaption>${f.title} <a href="${url(f.id)}">Explore ${f.name}</a></figcaption></figure>`).join('')}</section>
<div class="wrap">
<section id="bots" class="story"><div><h2>One mention starts the investigation.</h2>
<p>Scout checks the logs and finds 412 failed requests. A deploy dropped the zero from a station code. The fix depends on a decision the team made months ago.</p>
<a href="/docs/bots#connect-slack">Connect a bot to Slack</a></div>
<div class="thread"><b># incidents</b><div><span class="maya">M</span><p><strong>Maya</strong><br><mark>@Mesa</mark> scout Why did forecasts disappear after the deploy?</p></div>
<div><img src="/img/scout.svg" width="38" height="38" alt=""><p><strong>Scout</strong><br>The importer saved LC-04 as LC-4. I kept the public ID and tested both formats. All 24 tests pass.</p></div>
<a href="/bots">See how Scout works</a></div></section>
<section id="memory" class="story reverse"><div><h2>Every agent remembers your project.</h2>
<p>Your team saved the reason station IDs must stay stable. Claude Code can use it today. Codex can pick it up tomorrow. The notes are Markdown files you own.</p><a href="/features/vault">Explore project memory</a></div>${screen('vault')}</section>
<section id="iphone" class="story"><div><h2>Your turn, wherever you are.</h2><p>Check the patch on your iPhone. Answer a permission request, leave a note on a line or see how much of your plan remains. The work stays on your Mac.</p><a href="/features/iphone">Meet Mesa for iPhone</a></div>${phones}</section>
<section class="directory" id="features"><h2>Inside Mesa</h2><div class="catalogue">${catalogue}</div></section>
<section id="faq" class="faq"><h2>Questions</h2><div>${questions.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join('')}</div></section>
<section id="download" class="close"><h2>Give Scout a first job.</h2>${getMac}</section></div>`,
);

function heading(name, title, intro, links = '') {
  return `<section class="heading wrap"><p class="label">${name}</p><h1>${title}</h1><p>${intro}</p>${links}</section>`;
}
page(
  '/features',
  'Features',
  'Explore Mesa for Mac, Linux and iPhone.',
  heading(
    'Features',
    'From the first question to the pull request.',
    'Choose a workflow to see it in Mesa.',
  ) + `<div class="wrap catalogue">${catalogue}</div>`,
);
for (const f of features) {
  const team = f.id === 'enterprise';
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
      f.name,
      f.title,
      f.intro,
      `<div class="actions"><a class="button" href="${team ? 'mailto:support@mesaai.dev' : guide}">${team ? 'Talk to us' : 'Read the guide'}</a><a href="${team ? '/docs/company-setup' : '/download'}">${team ? 'Deployment guide' : 'Get Mesa'}</a></div>`,
    ) +
      `<div class="wrap feature">${screen(f.shot, true)}<div class="steps prose">${details}</div><div class="actions"><a href="${guide}">${f.name} documentation</a><a href="/features">All features</a></div></div>`,
  );
}

page(
  '/download',
  'Download',
  'Get the Mac app, Linux CLI or iPhone beta.',
  heading(
    'Download',
    'Get Mesa.',
    'Use your existing coding agent subscription. No Mesa account needed.',
  ) +
    `<div class="wrap prose downloads"><section><h2>macOS</h2><p>One universal installer for Apple silicon and Intel. Requires macOS 14 or later. Open the disk image and drag Mesa to Applications.</p>${getMac}<p><a href="/docs">Set up your first project</a></p></section>
<section id="linux"><h2>Linux CLI</h2><p>For Ubuntu 22.04 or later on x86-64 or arm64. Download and inspect the installer, then run it on your Linux host.</p>
<a href="${download}install.sh">Download install.sh</a><pre><code>sh install.sh
mesa doctor</code></pre><a href="/docs/machines">Connect from a Mac</a></section>
<section id="iphone"><h2>iPhone</h2><p>Join the private TestFlight beta. Once invited, pair with an awake Mac in Settings &gt; Phone.</p><a href="${beta}">Request an invitation</a></section></div>`,
);

const feed = read('CHANGELOG.md')
  .split(/^## /m)
  .slice(1)
  .map((section) => {
    const [heading, ...lines] = section.split('\n');
    const [version, date] = heading.split(' - ');
    if (!/^\d+\.\d+\.\d+(-beta\.\d+)?$/.test(version) || !/^\d{4}-\d{2}-\d{2}$/.test(date))
      throw Error(heading);
    const path = '/changelog/' + version;
    const notes = lines.join('\n').replace(/ See \[Mesa 0\.1\.0\].*$/m, '');
    const highlights =
      notes
        .split('\n')
        .filter((line) => line.startsWith('- '))
        .slice(0, 3)
        .join('\n') || notes;
    page(
      path,
      'Mesa ' + version,
      'Release notes for Mesa ' + version,
      `<article class="wrap prose release"><a href="/changelog">All releases</a><h1>Mesa ${version}</h1><time>${date}</time>${md.render(notes)}</article>`,
    );
    return `<article><time>${date}</time><div><h2><a href="${path}">Mesa ${version}</a></h2>${md.render(highlights)}<a href="${path}">Read the ${version} release notes</a></div></article>`;
  });
page(
  '/changelog',
  'Changelog',
  'Release notes for every version of Mesa.',
  heading('Changelog', 'What changed in Mesa.', 'Highlights from each release, newest first.') +
    `<div class="wrap prose feed">${feed.join('')}</div>`,
);
console.log(`Built ${features.length} feature pages and ${feed.length} releases.`);
