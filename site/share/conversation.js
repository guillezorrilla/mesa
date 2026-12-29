// The Conversation tab: turns, drawn some at a time as they are scrolled to, and the prompts as an index.
import { pathParts, total } from './changes.js';
import { counted, counts, el } from './dom.js';
import { codeBlock, markdown } from './markdown.js';

/** How many turns are drawn at a time. */
const PAGE = 20;

/** `messages` as turns: what the person said, with all that follows it. */
export function turnsOf(messages) {
  const turns = [];
  for (const message of messages) {
    const said = message.from === 'you' || message.from === 'command';
    if (said || !turns.length) turns.push({ prompt: said ? message : undefined, rest: [] });
    if (!said) turns.at(-1).rest.push(message);
  }
  return turns;
}

function stepsView(message) {
  const line = (s) => el('li', {}, s.status === 'failed' ? `${s.line} (failed)` : s.line);
  const lines = message.steps.map(line);
  return el('details', { class: 'steps' }, el('summary', {}, message.text), el('ul', {}, lines));
}

/** The files a turn's steps edited, each one's counts summed. */
function editsView(messages) {
  const files = new Map();
  for (const { path, added, removed } of messages.flatMap((m) => m.edits)) {
    const was = files.get(path) ?? { added: 0, removed: 0 };
    files.set(path, { path, added: was.added + added, removed: was.removed + removed });
  }
  if (!files.size) return [];
  const all = [...files.values()];
  const said = el('p', {}, `Changed ${counted(all.length, 'file')}`, counts(total(all)));
  const rows = all.map((f) => el('li', {}, ...pathParts(f.path), counts(f)));
  return [el('section', { class: 'edits' }, said, el('ul', {}, rows))];
}

function turnView({ prompt, rest }) {
  return el(
    'section',
    { class: 'turn', tabindex: '-1' },
    prompt ? [el('p', { class: 'prompt' }, prompt.text)] : [],
    prompt?.output ? [codeBlock('It printed', prompt.output)] : [],
    rest.flatMap((m) => (m.from === 'steps' ? [stepsView(m)] : markdown(m.text))),
    editsView(rest),
  );
}

const firstLine = (text) => (text.trim().split('\n')[0] || 'No words').slice(0, 90);

/** The index and the turns. */
export function conversationView(bundle, signal) {
  const turns = turnsOf(bundle.messages);
  const prompts = turns.flatMap(({ prompt }, at) =>
    prompt ? [{ at, text: firstLine(prompt.text) }] : [],
  );
  const drawn = [];
  const list = el('div', { class: 'turns' });
  const end = el('div', {});

  const draw = (upTo) => {
    while (drawn.length < Math.min(upTo, turns.length)) {
      const view = turnView(turns[drawn.length]);
      view.dataset.turn = String(drawn.length);
      drawn.push(view);
      list.append(view);
      seen.observe(view);
    }
    if (drawn.length === turns.length) near.disconnect();
  };
  const goTo = (turn) => {
    draw(turn + PAGE);
    drawn[turn].scrollIntoView();
    drawn[turn].focus({ preventScroll: true });
  };

  const buttons = new Map(
    prompts.map(({ at, text }) => [
      at,
      el('button', { type: 'button', on: { click: () => goTo(at) } }, text),
    ]),
  );
  const menu = el(
    'select',
    { 'aria-label': 'Prompts', on: { change: () => goTo(Number(menu.value)) } },
    prompts.map(({ at, text }, n) =>
      el('option', { value: String(at) }, `Prompt ${n + 1} of ${prompts.length}: ${text}`),
    ),
  );
  let marked;
  const here = (turn) => {
    if (!buttons.has(turn)) return;
    marked?.removeAttribute('aria-current');
    marked = buttons.get(turn);
    marked.setAttribute('aria-current', 'true');
    menu.value = String(turn);
  };
  // The turn at the top of the window is where the reader is.
  const seen = new IntersectionObserver(
    (entries) => {
      const at = entries.filter((e) => e.isIntersecting).map((e) => Number(e.target.dataset.turn));
      if (at.length) here(Math.min(...at));
    },
    { rootMargin: '-90px 0px -80% 0px' },
  );
  const near = new IntersectionObserver(
    (entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      draw(drawn.length + PAGE);
      // Watched anew: one that stays in sight is told of only once.
      near.unobserve(end);
      if (drawn.length < turns.length) near.observe(end);
    },
    { rootMargin: '1500px' },
  );
  signal?.addEventListener('abort', () => {
    near.disconnect();
    seen.disconnect();
  });
  draw(PAGE);
  if (drawn.length < turns.length) near.observe(end);
  if (prompts.length) here(prompts[0].at);
  const older = bundle.older ? [el('p', { class: 'quiet' }, 'Older turns were not shared.')] : [];
  const report = bundle.report
    ? [el('p', { class: 'prompt' }, `Report (${bundle.report.kind}) ${bundle.report.message}`)]
    : [];
  const empty = turns.length ? [] : [el('p', { class: 'quiet' }, 'No transcript was available.')];
  const main = el('main', {}, report, older, empty, list, end);
  if (prompts.length < 2) return [main];
  return [
    el('nav', { class: 'index', 'aria-label': 'Prompts' }, menu, [...buttons.values()]),
    main,
  ];
}
