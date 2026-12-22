// The Changes tab: a share's diff by file, read from the patch itself.
import { counted, counts, el } from './dom.js';

/** How many lines of a file are drawn at a time. */
const LINES = 600;
/** Files are open from the start while the whole patch is this short. */
const OPEN = 400;

/** The files `patch` changes: each one's path, its counts and its lines from the first hunk on. */
export function patchFiles(patch) {
  const files = [];
  let file;
  for (const line of patch.replace(/\n$/, '').split('\n')) {
    if (line.startsWith('diff --git ')) {
      file = { path: line.slice(11), added: 0, removed: 0, lines: [], old: '' };
      files.push(file);
    } else if (!file) continue;
    else if (file.lines.length || line.startsWith('@@')) {
      file.lines.push(line);
      if (line.startsWith('+')) file.added += 1;
      if (line.startsWith('-')) file.removed += 1;
    } else if (line.startsWith('--- ')) file.old = line.slice(4);
    else if (line.startsWith('+++ ')) {
      const path = line.slice(4);
      file.path = (path === '/dev/null' ? file.old : path).replace(/^("?)[ab]\//, '$1');
    } else if (line.startsWith('rename to ')) file.path = line.slice(10);
  }
  return files;
}

/** Every file of a share's diff: the patch's own, then those left out of it. */
export const filesOf = (bundle) => [
  ...patchFiles(bundle.patch),
  ...bundle.files.filter((f) => f.leftOut).map((f) => ({ ...f, lines: [] })),
];

export const total = (files) => ({
  added: files.reduce((n, f) => n + f.added, 0),
  removed: files.reduce((n, f) => n + f.removed, 0),
});

const KINDS = { '+': 'add', '-': 'cut', '@': 'hunk', '\\': 'hunk' };

/** `src/app/main.ts` as its name, then its folder. */
export function pathParts(path) {
  const cut = path.lastIndexOf('/');
  const folder = path.slice(0, Math.max(cut, 0));
  return [el('b', {}, path.slice(cut + 1)), el('span', { class: 'folder' }, folder)];
}

function fileView(file, open) {
  const said = file.leftOut ? 'Left out: an env file, a binary or too large' : 'No lines to show';
  const body = el('div', { class: 'patch', tabindex: '0', role: 'group', 'aria-label': file.path });
  let drawn = 0;
  const more = () => {
    body.querySelector('button')?.remove();
    const lines = file.lines.slice(drawn, drawn + LINES);
    body.append(...lines.map((l) => el('div', { class: KINDS[l[0]] }, l || ' ')));
    drawn += lines.length;
    const left = file.lines.length - drawn;
    const label = `Show more, ${counted(left, 'line')} left`;
    if (left > 0) body.append(el('button', { type: 'button', on: { click: more } }, label));
  };
  // Drawn when it is first opened.
  const toggle = ({ target }) => {
    if (target.open && drawn === 0) more();
  };
  return el(
    'details',
    { class: 'file', open, on: { toggle } },
    el('summary', {}, ...pathParts(file.path), counts(file)),
    file.lines.length ? body : el('p', { class: 'quiet' }, said),
  );
}

export function changesView(files) {
  const lines = files.reduce((n, f) => n + f.lines.length, 0);
  return files.map((file) => fileView(file, lines <= OPEN));
}
