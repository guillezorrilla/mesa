import { features } from './features.mjs';
import { page, screen, url } from './layout.mjs';
import { film, icon } from './media.mjs';

export const icons = {
  bots: 'Bot',
  sessions: 'Workflow',
  chat: 'MessagesSquare',
  logs: 'ChartNoAxesCombined',
  tickets: 'Tickets',
  reviews: 'GitPullRequest',
  automations: 'AlarmClock',
  vault: 'BookOpen',
  decisions: 'Compass',
  usage: 'ChartPie',
  sharing: 'Share2',
  machines: 'Server',
  iphone: 'Smartphone',
  enterprise: 'Building2',
};
const groups = [
  ['Work with agents', ['bots', 'sessions', 'chat', 'machines']],
  ['Ship a change', ['tickets', 'logs', 'reviews', 'automations']],
  ['Keep the context', ['vault', 'decisions', 'usage']],
  ['Work together', ['sharing', 'iphone', 'enterprise']],
];
const byId = (id) => features.find((f) => f.id === id);
export const catalogue = groups
  .map(
    ([title, ids]) =>
      `<div><h3>${title}</h3>${ids.map((id) => `<a href="${url(id)}">${icon(icons[id])}${byId(id).name}</a>`).join('')}</div>`,
  )
  .join('');

export const thread = `<div class="thread"><b># incidents</b><div><span class="maya">M</span><p><strong>Maya</strong><br><mark>@Mesa</mark> scout Why did forecasts disappear after the deploy?</p></div>
<div><img src="/img/scout.svg" width="38" height="38" alt=""><p><strong>Scout</strong><br>The importer saved LC-04 as LC-4. I kept the public ID and tested both formats. All 24 tests pass. Open a pull request?</p></div></div>`;

function story(title, body, href, label, visual, reverse = false) {
  return `<section class="story${reverse ? ' reverse' : ''}"><div><h2>${title}</h2><p>${body}</p><a href="${href}">${label}</a></div>${visual}</section>`;
}
function faq(items) {
  return `<section class="faq"><h2>Questions</h2><div>${items.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join('')}</div></section>`;
}
export function heading(title, intro, links = '') {
  return `<section class="heading wrap"><h1>${title}</h1><p>${intro}</p>${links}</section>`;
}
export function directory() {
  page(
    '/features',
    'Features',
    'Explore the tools in a Mesa project.',
    heading(
      'Explore Mesa',
      'Start with a Slack request, a failed deploy or a ticket. Follow the work through review.',
    ) +
      `<div class="wrap"><nav class="jump" aria-label="Workflows">${groups.map(([title, ids]) => `<a href="#${ids[0]}">${title}</a>`).join('')}</nav>
 ${groups
   .map(
     ([title, ids]) =>
       `<section class="collection" id="${ids[0]}"><h2>${title}</h2><div class="gallery">${ids
         .map(byId)
         .map(
           (f) =>
             `<article>${screen(f.shot)}<h3><a href="${url(f.id)}">${icon(icons[f.id], 22)}${f.name}</a></h3><p>${f.intro}</p><div class="pair"><a href="${url(f.id)}">Explore</a><a href="/docs/${f.id}">Read the guide</a></div></article>`,
         )
         .join('')}</div></section>`,
   )
   .join('')}</div>`,
  );
}
export function bots() {
  const body = `<section class="wrap lead"><div><h1>Give Scout a job in Slack.</h1><p>Ask a question in a channel. Your bot works in a project on your machine and brings the answer back to the thread.</p><div class="actions"><a class="button" href="/docs/bots">Create a bot</a><a href="/docs/slack">Connect Slack</a></div></div>${thread}</section>
 <div class="wrap"><h2>Inside Scout's workspace</h2><p class="lede">Expand the commands behind the answer. Check the goal it serves, the next scheduled run and how much of the weekly budget remains.</p>${film('scout')}
 ${story('A goal that lasts beyond one conversation', 'Give Scout a milestone, such as two weeks of clean imports. Each new reading updates the chart. Open a report to see what changed between runs.', '/docs/goals', 'Set a goal', screen('goals'))}
 ${story('Decide when it wakes up', 'Use a heartbeat to advance a goal, a check-in to take a reading or an automation to react to a ticket. Pause a bot when its work needs a second look.', '/docs/goals#schedule-a-check-in', 'Schedule a check-in', screen('schedule'), true)}
 ${story('Choose who can ask', 'Connect your own Slack app. Start with just yourself and allow specific teammates by member ID. A request runs with the access of the signed-in agent.', '/docs/slack', 'Set up a Slack app', screen('slack'))}
 ${faq([
   ['Do I need Slack?', 'No. Ask in Home chat, schedule a run, or use a ticket or pull request.'],
   [
     'Does Scout read the whole channel?',
     'It receives the mention. Put the details in that message so the bot has the context it needs.',
   ],
   [
     'What happens when I close the lid?',
     'A bot on your Mac needs the Mac awake. You can run bots on a separate Linux host. Check the machine that runs your Slack connection too.',
   ],
 ])}
 <div class="close"><h2>Try a first request.</h2><a href="/docs/bots" class="button">Create a bot</a></div></div>`;
  page('/bots', 'Bots and Slack', byId('bots').intro, body);
}
export function enterprise() {
  const contact = '<a href="mailto:support@mesaai.dev" class="button">Talk to us</a>';
  const limits = [
    [
      'Agent access',
      'Choose which coding agents people can start and when they ask for approval. Your existing provider accounts stay in use.',
      'company-setup',
      'Agent rules',
      'SlidersHorizontal',
    ],
    [
      'Work sign-in',
      'Check a work identity before someone starts a session. Review provider support before a pilot.',
      'company-sign-in',
      'Identity providers',
      'KeyRound',
    ],
    [
      'Session sharing',
      'Limit links to your organization, permit anyone with a link or disable sharing. Review storage options separately.',
      'sharing',
      'Sharing options',
      'Share2',
    ],
    [
      'Audit log',
      'Record activity such as project names and commands. Prompts and replies stay out of the log.',
      'audit-log',
      'See recorded fields',
      'ScrollText',
    ],
  ];
  page(
    '/enterprise',
    'Enterprise',
    byId('enterprise').intro,
    `<div class="wrap">
 <section class="lead"><div><h1>Mesa for your engineering team</h1><p>Share a library of skills and bots. Set rules for managed Macs and let developers see what their organization controls.</p><div class="actions">${contact}<a href="/docs/company-setup">Deployment guide</a></div></div>${screen('enterprise', true)}</section>
 <section class="policy-list"><h2>What you can enforce</h2><p class="lede">Choose the controls your company needs. Deliver them with your device management system.</p>
 ${limits.map(([name, desc, id, cta, symbol]) => `<div><h3>${icon(symbol, 22)}${name}</h3><p>${desc}</p><a href="/docs/${id}">${cta}</a></div>`).join('')}</section>
 ${story('A shared library in your repository', 'Invite teammates to a private GitHub or Bitbucket library. Review proposed changes in pull requests. Each developer can choose which shared bots to use.', '/docs/company-people', 'What developers see', screen('library'), true)}
 ${story('Pilot on one Mac first', 'Generate a configuration in Settings, inspect the file and test it with your identity provider. Validate it on a pilot device before you deploy it more broadly.', '/docs/company-setup#not-tried-for-real', 'Check rollout limits', screen('agents'))}
 ${faq([
   [
     'Do we need device management?',
     'A team can use the shared library on its own. Enforced settings require managed Macs.',
   ],
   [
     'Can we run our own Broker?',
     'Yes, in your Cloudflare account. Plan to pair phones and reconnect ticket tools. Phone push notifications require the hosted Broker.',
   ],
   [
     'Where do policies apply?',
     'Inside Mesa on managed Macs. Configure provider controls, separate Linux hosts and other terminals independently.',
   ],
 ])}
 <div class="close"><h2>Plan a pilot.</h2>${contact}</div></div>`,
  );
}
