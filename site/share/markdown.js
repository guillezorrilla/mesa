// An agent's reply drawn from its Markdown, as elements and text: no HTML in it is HTML, no image is
// fetched, and a link says where it goes.
import { copyButton, el } from './dom.js';

/** Text longer than this has no code, bold or links drawn, so none can make the pattern below slow. */
const INLINE_MAX = 4000;
const INLINE = /`([^`]+)`|\*\*([^*]+)\*\*|!?\[([^\]]*)\]\(([^()\s]+)\)|(https?:\/\/[^\s<>()*]+)/g;

function link(label, to) {
  const url = /^https?:\/\//i.test(to) && URL.canParse(to) ? new URL(to) : undefined;
  if (!url) return [label === to ? label : `${label} (${to})`];
  const props = { href: url.href, rel: 'noopener noreferrer nofollow', target: '_blank' };
  const drawn = el('a', props, label || to);
  // A label that names another place says where it really goes.
  const same = URL.canParse(label) && new URL(label).origin === url.origin;
  return same ? [drawn] : [drawn, ` (${url.host})`];
}

/** One paragraph's text with its code, bold and links. */
export function inline(text) {
  if (text.length > INLINE_MAX) return [text];
  const out = [];
  let at = 0;
  for (const found of text.matchAll(INLINE)) {
    const [whole, code, bold, label, to, bare] = found;
    out.push(text.slice(at, found.index));
    if (code !== undefined) out.push(el('code', {}, code));
    else if (bold !== undefined) out.push(el('strong', {}, bold));
    else if (to !== undefined) out.push(...link(label, to));
    else out.push(...link(bare, bare));
    at = found.index + whole.length;
  }
  out.push(text.slice(at));
  return out.filter((part) => part !== '');
}

export function codeBlock(name, code) {
  return el(
    'figure',
    { class: 'code' },
    el(
      'figcaption',
      {},
      el('span', {}, name || 'Code'),
      copyButton(() => code),
    ),
    el('pre', { tabindex: '0' }, el('code', {}, code)),
  );
}

const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(\S.*)$/;
const FENCE = /^\s{0,3}(`{3,}|~{3,})(.*)$/;
const cells = (line) =>
  line
    .trim()
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((cell) => cell.trim());

function table([head, , ...body]) {
  const row = (tag, line) =>
    el(
      'tr',
      {},
      cells(line).map((cell) => el(tag, {}, ...inline(cell))),
    );
  const rows = body.map((line) => row('td', line));
  const drawn = el('table', {}, el('thead', {}, row('th', head)), el('tbody', {}, rows));
  return el('div', { class: 'scroll', tabindex: '0' }, drawn);
}

function items(lines) {
  const found = [];
  for (const line of lines) {
    const item = ITEM.exec(line);
    if (item) found.push({ deep: item[1].length > 1, text: item[3] });
    else found.at(-1).text += `\n${line.trim()}`;
  }
  return found.map(({ deep, text }) => el('li', { class: deep && 'deep' }, ...inline(text)));
}

/** `text` as blocks. */
export function markdown(text) {
  const lines = text.replaceAll('\r\n', '\n').split('\n');
  const out = [];
  let at = 0;
  /** The lines from here on, while they `pass`. */
  const take = (pass) => {
    const from = at;
    while (at < lines.length && pass(lines[at])) at += 1;
    return lines.slice(from, at);
  };
  const startsTable = () =>
    lines[at].includes('|') &&
    (lines[at + 1] ?? '').includes('-') &&
    /^[\s|:-]+$/.test(lines[at + 1]);
  const goesOn = (line) =>
    line.trim() !== '' && !FENCE.test(line) && !ITEM.test(line) && !/^(#{1,6}\s|>)/.test(line);
  while (at < lines.length) {
    const line = lines[at];
    const fence = FENCE.exec(line);
    const heading = /^#{1,6}\s+(\S.*)$/.exec(line);
    const item = ITEM.exec(line);
    if (line.trim() === '') at += 1;
    else if (fence) {
      at += 1;
      const mark = fence[1];
      const ends = (l) => l.trim().startsWith(mark) && l.trim().replaceAll(mark[0], '') === '';
      const code = take((l) => !ends(l));
      at += 1;
      out.push(codeBlock(fence[2].trim().slice(0, 200), code.join('\n')));
    } else if (heading) {
      at += 1;
      out.push(el('h3', {}, ...inline(heading[1])));
    } else if (line.startsWith('>')) {
      const said = take((l) => l.startsWith('>')).map((l) => l.replace(/^>\s?/, ''));
      out.push(el('blockquote', {}, ...inline(said.join('\n'))));
    } else if (item) {
      const drawn = items(take((l) => ITEM.test(l) || /^\s+\S/.test(l)));
      const from = Number.parseInt(item[2], 10);
      out.push(Number.isNaN(from) ? el('ul', {}, drawn) : el('ol', { start: from }, drawn));
    } else if (startsTable()) out.push(table(take((l) => l.includes('|'))));
    else {
      // This line at least, whatever it looks like.
      at += 1;
      out.push(el('p', {}, ...inline([line, ...take(goesOn)].join('\n'))));
    }
  }
  return out;
}
