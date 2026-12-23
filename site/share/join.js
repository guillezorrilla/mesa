// The page an invitation to a company's library opens (ADR-0042). The invitation is what follows the #: it
// is read here and handed to Mesa on this Mac, and is sent to no server and written nowhere.
import { copyButton, el } from './dom.js';
import { backAgain, hand, onMac } from './hand.js';
import { invitationAt } from './invitation.js';

const DMG = 'https://github.com/guillezorrilla/mesa/releases/latest/download/Mesa_universal.dmg';
const download = (accent) =>
  el('a', { class: accent ? 'btn accent' : 'btn', href: DMG }, 'Download Mesa for macOS');
const copyLink = () => copyButton(() => location.href, 'Copy the link');
const NEEDS = 'It is free, and needs macOS 14 or later.';

function draw(title, ...content) {
  const page = document.getElementById('page');
  page.replaceChildren(
    el('main', { class: 'join' }, el('h1', {}, el('span', { role: 'alert' }, title)), ...content),
  );
}

/** For someone who has no Mesa, or one that is too old. */
const without = () =>
  el(
    'section',
    {},
    el('h2', {}, 'No Mesa yet?'),
    el(
      'ol',
      {},
      el('li', {}, `Download Mesa and open it. ${NEEDS}`),
      el('li', {}, 'Come back to this page and press Open in Mesa.'),
    ),
    el('div', { class: 'row' }, download(false)),
    el(
      'p',
      { class: 'quiet' },
      'Mesa 1.0.0 and older cannot open an invitation. If nothing happens, update Mesa and try again.',
    ),
  );

const onlyMac = () => [
  el('p', {}, 'Mesa is a Mac app. Open this link on your Mac.'),
  el('div', { class: 'row' }, copyLink()),
];

function invited({ app, newer, name, from, place }) {
  const mac = onMac();
  const open = { type: 'button', class: 'btn accent', on: { click: () => hand(app) } };
  const opens = mac
    ? [el('div', { class: 'row' }, el('button', open, 'Open in Mesa')), without()]
    : onlyMac();
  if (newer)
    draw(
      'This invitation is from a newer Mesa',
      el('p', {}, 'This page cannot read it. Update Mesa, then open it there.'),
      opens,
    );
  else
    draw(
      name ? `Join ${name} in Mesa` : 'Join your company in Mesa',
      el('p', {}, 'You get the skills, bots and notes your colleagues share. Mesa asks you first.'),
      el(
        'dl',
        {},
        el('div', {}, el('dt', {}, 'The library is at'), el('dd', {}, place)),
        from ? el('div', {}, el('dt', {}, 'It says it is from'), el('dd', {}, from)) : [],
      ),
      el(
        'p',
        { class: 'quiet' },
        'Anyone can make an invitation, and nobody has checked this one. Look at the address before you join.',
      ),
      el(
        'p',
        { class: 'quiet' },
        'Your company has to let you into the library first. If Mesa cannot open it, look for an email from GitHub or Bitbucket, or ask whoever sent you this link.',
      ),
      opens,
    );
  if (mac && !backAgain()) hand(app);
}

function start() {
  const invitation = invitationAt(location.hash);
  if (invitation?.app) return invited(invitation);
  const gets = onMac() ? el('div', { class: 'row' }, download(true)) : onlyMac();
  if (invitation)
    return draw(
      'This invitation is not whole',
      el(
        'p',
        {},
        'Part of the link is missing or changed. Copy the whole link again, up to its last character, or ask for a new one.',
      ),
      onMac()
        ? [el('h2', {}, 'No Mesa yet?'), el('p', {}, `You can download it now. ${NEEDS}`), gets]
        : [],
    );
  // The message a company sends has this address alone when it shares no library.
  draw(
    'Set up Mesa on your Mac',
    el(
      'p',
      {},
      `Download Mesa and open it. ${NEEDS} If your company manages Mesa on your Mac, it first shows you what your company set and what it can see.`,
    ),
    gets,
    el(
      'p',
      { class: 'quiet' },
      'There is no invitation in this link. If you expected one, ask for the whole link, up to its last character.',
    ),
  );
}

// Another link pasted over this one changes only what is after the #, which loads nothing by itself.
addEventListener('hashchange', () => location.reload());
start();
