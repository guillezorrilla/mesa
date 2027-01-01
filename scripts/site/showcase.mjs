import { features } from './features.mjs';
import { page, screen, url } from './layout.mjs';
import { icon, walkthrough } from './media.mjs';

export const icons = {
  bots: 'Bot',
  sessions: 'Workflow',
  chat: 'MessagesSquare',
  logs: 'ChartNoAxesCombined',
  tickets: 'Tickets',
  api: 'Cable',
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
  ['Ship a change', ['tickets', 'api', 'logs', 'reviews', 'automations']],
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
 <div class="wrap"><h2>Inside Scout's workspace</h2><p class="lede">Expand the commands behind the answer. Check the goal it serves, the next scheduled run and how much of the weekly budget remains.</p>${walkthrough('bots')}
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
  const contact =
    '<a href="mailto:support@mesaai.dev?subject=Mesa%20Enterprise" class="button">Contact Mesa</a>';
  const limits = [
    [
      'Agent permissions',
      'Let engineers use Claude Code and Codex, require approval before changes and tighten checks on risky commands.',
      'company-setup#the-agents-own-settings',
      'Agent settings',
      'SlidersHorizontal',
    ],
    [
      'Work sign-in',
      'Require engineers to sign in with their work account before starting a session. Test your identity provider during setup.',
      'company-sign-in',
      'Identity providers',
      'KeyRound',
    ],
    [
      'Session links',
      'Keep shared sessions inside your company, allow anyone with the link to open them or turn sharing off.',
      'sharing',
      'Sharing options',
      'Share2',
    ],
    [
      'Audit log',
      'Record projects, branches, Mesa commands, decisions and costs for the work profile. The log excludes prompts, replies, notes and file contents.',
      'audit-log',
      'Recorded fields',
      'ScrollText',
    ],
  ];
  page(
    '/enterprise',
    'Enterprise',
    byId('enterprise').intro,
    `<div class="wrap">
 <section class="lead company"><div><h1>Set the rules for coding agents across your team.</h1>
 <p>Share the bots and skills your engineers rely on. On managed Macs, choose which agents can run, when they need approval and whether to record activity.</p>
 <div class="actions">${contact}<a href="#pilot">Plan a pilot</a></div></div>
 <div class="work-mac">
 <div class="switches"><button type="button" aria-pressed="true" aria-controls="developer">${icon('Laptop')}Developer view</button><button type="button" aria-pressed="false" aria-controls="admin">${icon('SlidersHorizontal')}IT setup</button></div>
 <figure id="developer"><div>${screen('welcome', true)}</div><figcaption>Mesa explains the audit log before the first session.</figcaption></figure>
 <figure id="admin" hidden><div>${screen('enterprise')}</div><figcaption>IT chooses which agents can run and when they ask first.</figcaption></figure></div></section>
 <section class="story reverse"><div><h2>Write your review checklist once.</h2>
 <p>Turn it into a skill in a private GitHub or Bitbucket repository. When a teammate adds a check for database migrations, review the change in a pull request. Once you merge it, Mesa automatically checks and installs the update on each participating Mac.</p>
 <p>Invite a new hire with one link. They get the same skills and can choose which bots to use, even without device management.</p>
 <a href="/docs/company-setup#shared-skills">Set up a shared library ${icon('ArrowRight')}</a></div>
 <ol class="library-flow">
 <li>${icon('GitPullRequest', 22)}<div>Check migrations for a rollback plan<small>Proposed change to the review skill</small></div></li>
 <li>${icon('BookLock', 22)}<div>Company library<small>Approved version in your private repository</small></div></li>
 <li><img src="/img/scout.svg" width="26" height="26" alt=""><div>Scout reviews the next pull request<small>Uses the updated checklist on a teammate's Mac</small></div></li>
 </ol></section>
 <section class="policy-list"><h2>What IT can enforce on a work Mac</h2><p class="lede">Pick the controls you need. Use your Mac management system to deliver them. Developers can see which settings IT has locked inside Mesa.</p>
 ${limits.map(([name, desc, id, cta, symbol]) => `<div><h3>${icon(symbol, 22)}${name}</h3><p>${desc}</p><a href="/docs/${id}">${cta} ${icon('ArrowUpRight', 16)}</a></div>`).join('')}</section>
 <section id="pilot" class="story"><div><h2>Try it on one Mac first.</h2><p>Start in Settings &gt; Organization. Preview what developers will see, export the configuration and have IT install it on a test Mac.</p>
 <p>The exported file still needs testing with a live device management service. Check sign-in, sharing and the audit record before rolling it out.</p>
 <a href="/docs/company-setup#not-tried-for-real">Review rollout limits ${icon('ArrowRight')}</a></div>${screen('organization')}</section>
 ${faq([
   [
     'Does joining a library give my company access to my sessions?',
     'No. Joining gives you shared skills and bots. A company that wants an audit log must configure it separately on managed Macs.',
   ],
   [
     'Can people see what gets recorded?',
     'Yes. Mesa explains the fields and profiles on first launch and in Settings > Organization. The setup guide uses a separate work profile. Its scheduler sends the record hourly, even when the window is closed.',
   ],
   [
     'Do these rules apply outside Mesa?',
     'They apply to agents started through Mesa on the managed Mac. Configure other terminals, provider accounts and separate Linux hosts independently.',
   ],
   [
     'Can we run our own Broker?',
     'Yes, in your Cloudflare account. Plan to pair phones and reconnect ticket tools. Phone push notifications require the hosted Broker.',
   ],
 ])}
 <div class="close"><h2>Discuss your rollout with us.</h2>${contact}</div></div>`,
  );
}
