// Elements made from text. Nothing of a share is ever parsed as HTML.

/** Characters that reorder or hide the text around them. */
const TRICKS = /[\u{202a}-\u{202e}\u{2066}-\u{2069}]/gu;

/** Characters that show as nothing, so that a name of them alone is none. */
const HIDDEN = /[\p{Cc}\p{Cf}]/gu;

/** The first `max` characters of `text` on one line, for a name someone else wrote; none when it is no text. */
export const oneLine = (text, max) =>
  typeof text === 'string'
    ? [...text.replace(/\s+/g, ' ').replace(HIDDEN, '').trim()].slice(0, max).join('')
    : '';

/** An element: `props` are its attributes (`on` its listeners), then its children, a string as text. */
export function el(name, props = {}, ...children) {
  const node = document.createElement(name);
  for (const [key, value] of Object.entries(props)) {
    if (key === 'on')
      for (const [type, run] of Object.entries(value)) node.addEventListener(type, run);
    else if (value === true) node.setAttribute(key, '');
    else if (value !== undefined && value !== false) node.setAttribute(key, value);
  }
  node.append(...children.flat().map((c) => (typeof c === 'string' ? c.replace(TRICKS, '') : c)));
  return node;
}

const ICONS = {
  info: ['M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20', 'M12 16v-4', 'M12 8h.01'],
  copy: [
    'M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2',
    'M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2',
  ],
};

/** One of lucide's icons, as the app has them. */
export function icon(name) {
  const make = (tag) => document.createElementNS('http://www.w3.org/2000/svg', tag);
  const svg = make('svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', 'true');
  for (const d of ICONS[name]) {
    const path = make('path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  return svg;
}

/** A button that copies what `text` gives, and says that it did. */
export function copyButton(text, name = 'Copy') {
  const label = el('span', { 'aria-live': 'polite' }, name);
  const copy = async () => {
    label.textContent = await navigator.clipboard.writeText(text()).then(
      () => 'Copied',
      () => 'Not copied',
    );
    setTimeout(() => {
      label.textContent = name;
    }, 2000);
  };
  return el('button', { type: 'button', class: 'copy', on: { click: copy } }, icon('copy'), label);
}

/** `+3 -1` */
export const counts = ({ added, removed }) =>
  el('span', { class: 'counts' }, el('ins', {}, `+${added}`), ' ', el('del', {}, `-${removed}`));

/** `1 file`, `2 files` */
export const counted = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;
