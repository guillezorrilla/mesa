// The share page (ADR-0041): the session a link names, fetched, opened and drawn in this browser. The
// key stays in the address; it is sent to no server and written nowhere.
import { changesView, filesOf, total } from './changes.js';
import { conversationView } from './conversation.js';
import { copyButton, counted, counts, el, icon } from './dom.js';
import { backAgain, byItself, hand, onMac, setByItself } from './hand.js';
import { elsewhere, shareAt } from './link.js';
import { fetched, opened, Shut, Unreached } from './open.js';
import { reportDialog } from './report.js';
import { requestView } from './request.js';

const page = document.getElementById('page');
const continues = document.getElementById('continue');
const AGENTS = { claude: 'Claude Code', codex: 'Codex', antigravity: 'Antigravity' };

const day = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' });
const time = new Intl.DateTimeFormat('en-US', {
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
});

/** `Dec 18, 2026, 14:05 to 15:32` */
function when(from, to) {
  const [start, end] = [new Date(from), new Date(to)];
  if (Number.isNaN(start.getTime())) return '';
  const began = `${day.format(start)}, ${time.format(start)}`;
  if (Number.isNaN(end.getTime())) return began;
  const sameDay = day.format(start) === day.format(end);
  return `${began} to ${sameDay ? '' : `${day.format(end)}, `}${time.format(end)}`;
}

/** `app`: the link the Mesa app may open where this page cannot. `there`: this page at mesaai.dev. */
function shut(title, detail, app, there) {
  const open = { type: 'button', class: 'btn accent', on: { click: () => hand(app) } };
  const said = [el('h1', {}, title), el('p', {}, detail)];
  if (app && onMac()) said.push(el('button', open, 'Open in Mesa'));
  if (there) said.push(el('a', { class: 'btn', href: there }, 'Try at mesaai.dev'));
  page.replaceChildren(el('main', { class: 'notice', role: 'alert' }, said));
}

function continueView(share, crew) {
  // The app's form of the link, which names no site, so a Mesa from before mesaai.dev reads it too.
  const command = `mesa open --from-share "${share.app}"`;
  const auto = el('input', { type: 'checkbox', checked: byItself() });
  auto.addEventListener('change', () => setByItself(auto.checked));
  const again = { type: 'button', class: 'btn', on: { click: () => hand(share.app) } };
  return el(
    'section',
    { class: 'continue', id: 'continue-here', tabindex: '-1' },
    el(
      'h2',
      {},
      crew
        ? 'Continue from the coordinator with the whole crew as context'
        : 'Continue in your own Mesa',
    ),
    el(
      'p',
      {},
      'Opens a new session on your Mac with this one as its context, in your copy of its project if you have one. Nothing goes back to the person who shared it.',
    ),
    el(
      'div',
      { class: 'command' },
      el('code', {}, command),
      copyButton(() => command),
    ),
    onMac()
      ? el(
          'div',
          { class: 'row' },
          el('button', again, 'Open in Mesa'),
          el('label', {}, auto, 'Open share links in Mesa by itself, in this browser'),
        )
      : [],
    el(
      'p',
      {},
      'Mesa 1.0.0 and older cannot open a shared session. If yours says the link is invalid, update Mesa and try again.',
    ),
  );
}

function tabList(views) {
  const show = (shown) => {
    for (const { tab, panel } of views) {
      tab.setAttribute('aria-selected', String(tab === shown));
      tab.tabIndex = tab === shown ? 0 : -1;
      panel.hidden = tab !== shown;
    }
  };
  for (const { tab } of views) {
    tab.addEventListener('click', () => show(tab));
    tab.addEventListener('keydown', ({ key }) => {
      if (key !== 'ArrowLeft' && key !== 'ArrowRight') return;
      // There are two at most, so either arrow goes to the other.
      const other = views.find((v) => v.tab !== tab)?.tab ?? tab;
      show(other);
      other.focus();
    });
  }
  show(views[0].tab);
  return el(
    'div',
    { role: 'tablist' },
    views.map((v) => v.tab),
  );
}

const view = (name, label, content) => ({
  tab: el(
    'button',
    { type: 'button', role: 'tab', id: `${name}-tab`, 'aria-controls': name },
    label,
  ),
  panel: el(
    'div',
    { id: name, class: name, role: 'tabpanel', 'aria-labelledby': `${name}-tab` },
    content,
  ),
});

function draw(share, root, expires) {
  if (!root.crew.length) return showSession(share, root, expires);
  const sessions = [root, ...root.crew];
  const picker = el(
    'select',
    { class: 'crew', 'aria-label': 'Shared session' },
    sessions.map((item, position) =>
      el(
        'option',
        { value: String(position) },
        position
          ? `#${position} ${item.title || item.project}${item.parent ? `, reports to #${item.parent}` : ''}`
          : `Coordinator and ${counted(root.crew.length, 'crew session')}`,
      ),
    ),
  );
  let reading = new AbortController();
  picker.addEventListener('change', () => {
    reading.abort();
    reading = new AbortController();
    showSession(share, sessions[Number(picker.value)], expires, picker, reading.signal);
    picker.focus();
  });
  showSession(share, root, expires, picker, reading.signal);
}

function showSession(share, bundle, expires, picker, signal) {
  const files = filesOf(bundle);
  const agent = [AGENTS[bundle.agent] ?? bundle.agent, bundle.model].filter(Boolean).join(', ');
  const facts = [
    bundle.project,
    agent,
    when(bundle.startedAt, bundle.endedAt),
    expires === undefined ? '' : `Link works until ${day.format(expires)}`,
    share.host ? `Kept at ${share.host}` : '',
  ].filter(Boolean);
  const views = [view('talk', ['Conversation'], conversationView(bundle, signal))];
  if (files.length) {
    const label = [`Changes, ${counted(files.length, 'file')} `, counts(total(files))];
    views.push(view('changes', label, changesView(files)));
  }
  const report = { type: 'button', on: { click: () => reportDialog(share) } };
  page.replaceChildren(
    el(
      'div',
      { class: 'head' },
      picker ?? [],
      el('h1', {}, bundle.title || 'A shared session'),
      el(
        'p',
        { class: 'facts' },
        facts.map((fact) => el('span', {}, fact)),
      ),
      el(
        'p',
        { class: 'warn' },
        el('span', {}, icon('info'), 'Shared by someone using Mesa. Mesa has not checked it.'),
        el('button', report, 'Report this page'),
      ),
      tabList(views),
    ),
    ...views.map((v) => v.panel),
    continueView(share, Boolean(picker)),
  );
  continues.hidden = false;
  continues.onclick = () => {
    const to = document.getElementById('continue-here');
    to.scrollIntoView();
    to.focus({ preventScroll: true });
  };
}

/** From here on the page can fetch from `host` alone: no header could name what only the link knows. */
function fetchOnlyFrom(host) {
  const content = `connect-src https://${host}`;
  document.head.append(el('meta', { 'http-equiv': 'Content-Security-Policy', content }));
}

async function start() {
  const share = shareAt(location);
  if (!share)
    return shut(
      'This is not a whole share link',
      'Part of it is missing or changed. Copy the whole link again, up to its last character.',
    );
  if (share.host) fetchOnlyFrom(share.host);
  /** The app is offered only a link that opens: a browser asks the person before each hand over. */
  const offer = () => onMac() && byItself() && !backAgain() && hand(share.app);
  try {
    const { sealed, expires } = await fetched(share);
    const bundle = await opened(sealed, share.key);
    if (bundle.kind === 'apiRequest') {
      document.title = 'Shared API request | Mesa';
      page.replaceChildren(
        requestView(
          bundle.method,
          () => hand(share.app),
          () => reportDialog(share),
        ),
      );
      return;
    }
    draw(share, bundle, expires);
    offer();
  } catch (why) {
    const there = why instanceof Unreached ? elsewhere(location) : undefined;
    if (there?.itself) return location.replace(there.url);
    if (!(why instanceof Shut))
      return shut(
        'This page could not show the share',
        'Reload the page, or open the link in Mesa.',
      );
    shut(why.message, why.detail, why.app ? share.app : undefined, there?.url);
    if (why.app === true) offer();
  }
}

// Another link pasted over this one changes only what is after the #, which loads nothing by itself.
addEventListener('hashchange', () => location.reload());
start();
