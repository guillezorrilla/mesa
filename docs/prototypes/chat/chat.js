const $ = (id) => document.getElementById(id);
const icon = (name) =>
  '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
  shapes[name] +
  '</svg>';
const esc = (text) =>
  String(text)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
function button(name, label, action, show = false) {
  return (
    '<button title="' +
    label +
    '" aria-label="' +
    label +
    '" data-action="' +
    action +
    '">' +
    icon(name) +
    (show ? label : '') +
    '</button>'
  );
}
document
  .querySelectorAll('[data-icon]')
  .forEach((b) => b.insertAdjacentHTML('afterbegin', icon(b.dataset.icon)));
const dialog = document.querySelector('dialog');
function modal(content, drawer = false) {
  dialog.classList.toggle('drawer', drawer);
  $('panel').innerHTML = content;
  dialog.showModal();
}
let timer;
function notice(text) {
  $('toast').textContent = text;
  $('toast').hidden = false;
  clearTimeout(timer);
  timer = setTimeout(() => ($('toast').hidden = true), 2500);
}
async function copy(text, html) {
  try {
    if (html)
      await navigator.clipboard.write([
        new ClipboardItem({
          'text/plain': new Blob([text], { type: 'text/plain' }),
          'text/html': new Blob([html], { type: 'text/html' }),
        }),
      ]);
    else await navigator.clipboard.writeText(text);
    notice('Copied');
  } catch {
    modal('<h2>Select and copy</h2><pre>' + esc(text) + '</pre>');
  }
}
const diff =
  '<pre class="diff"><span>  18   const key = session.id</span><span class="del">- 19   drafts.clear()</span><span class="add">+ 19   if (sent) drafts.delete(key)</span><span class="add">+ 20   return drafts.get(key) ?? ""</span></pre>';
const tools = [
  ['Search', 'drafts', 'rg drafts src', 'src/composer.ts:18\nsrc/drafts.ts:5'],
  ['Read', 'drafts.ts', 'cat src/drafts.ts', 'export const drafts = new Map()'],
  [
    'Read',
    'composer.test.ts',
    'cat tests/composer.test.ts',
    'it("clears after sending", sendDraft)',
  ],
  ['Read', 'composer.ts', 'cat src/composer.ts', 'const key = session.id\ndrafts.clear()'],
  ['Run', 'Check references', 'rg "drafts.clear" src', 'src/composer.ts:19: drafts.clear()'],
  ['Run', 'Reproduce draft loss', 'pnpm test composer', 'Expected "review my patch", received ""'],
  ['Run', 'Check types', 'pnpm typecheck', 'No errors'],
  ['Run', 'Verify session switching', 'pnpm test composer', 'Running composer.test.ts'],
];
const sessions = [
  [
    [
      'Keep my draft when I switch sessions. Add a regression test.',
      'I found the reset in **composer.ts**. I’ll keep drafts by session and clear only the one that was sent.',
    ],
  ],
  [
    [
      'When does a draft clear?',
      'Only after a **successful send**. Switching sessions or cancelling a send leaves the draft in place.',
    ],
  ],
  [
    'Session keys',
    'Draft storage',
    'Keyboard shortcuts',
    'Quoted text',
    'Large pastes',
    'Dropped files',
    'Retry handling',
    'Queue order',
    'Pinned messages',
    'Search results',
    'Scroll position',
    'Release notes',
  ].map((topic, i) => [
    'Review ' + topic.toLowerCase() + ' before we ship.',
    [
      'Use the stable session ID so renaming a thread leaves its draft intact.',
      'Store unsent text per session. Restore the draft when the composer mounts.',
      'Keep Shift+Enter for a new line. Only recall history at the start of an empty draft.',
      'Keep a link back to the source message. Let the reader remove the quote before sending.',
      'Fold a long paste into a short preview. Preserve the original whitespace on send.',
      'Show the filename before sending and leave a way to remove each attachment.',
      'Keep failed sends in the composer so the user can correct the message.',
      'Send the oldest queued message first. Editing it should keep its position.',
      'A pin belongs to one chat. Keep the pinned list available as older turns load.',
      'Step through matching messages in order and bring the selected text into view.',
      'Keep the first visible line anchored when older turns load above it.',
      'Mention draft recovery and the new queue controls. Include the keyboard shortcuts.',
    ][i],
  ]),
];
const draft = $('draft'),
  log = $('log'),
  scrollBox = $('scroll');
// Repeat the review across test conditions to exercise long scroll and find.
const scenarios = [
  'keyboard only',
  'offline',
  'after restart',
  'in dark mode',
  'with a slow connection',
  'in a narrow pane',
  'after a failed send',
  'with two sessions',
  'before release',
];
sessions[2] = scenarios.flatMap((condition) =>
  sessions[2].map(([question, answer]) => [question.replace('before we ship', condition), answer]),
);
let preview = false,
  current = 0,
  busy = true,
  state,
  selected = '',
  started = Date.now();
const states = sessions.map((_, i) => ({
  draft: '',
  queue: [],
  files: [],
  pastes: [],
  history: [],
  pins: new Set(),
  extra: [],
  stash: '',
}));
const renderText = (text) => esc(text).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
function message(text, you = false) {
  const row = document.createElement('article');
  row.className = you ? 'you' : 'reply';
  row.dataset.text = text;
  row.innerHTML =
    '<div class="body">' +
    renderText(text) +
    '</div><div class="actions">' +
    (!you
      ? '<span>' +
        ($('agent').selectedIndex === 2
          ? 'Antigravity'
          : $('agent').selectedIndex
            ? 'Sonnet 4.5 / 18s / 890 tokens'
            : 'GPT-5 / 18s / 890 tokens') +
        '</span>'
      : '') +
    button('Copy', 'Copy Markdown', 'copy') +
    button('Code', 'Raw Markdown', 'raw') +
    button('TextQuote', 'Quote', 'quote') +
    button('Pin', 'Pin message', 'pin') +
    button('GitFork', 'Fork or rewind', 'fork') +
    (you
      ? button('SquarePen', 'Edit and resend', 'edit')
      : button('BookOpen', 'Copy rich text', 'rich')) +
    '</div>';
  row.querySelector('[data-action=pin]').setAttribute('aria-pressed', state.pins.has(text));
  row.oncontextmenu = (e) => {
    if (getSelection().toString()) return;
    e.preventDefault();
    modal(
      '<h2>Message actions</h2>' +
        Array.from(row.querySelectorAll('button'), (b) => '<button>' + b.title + '</button>').join(
          '',
        ),
    );
    $('panel')
      .querySelectorAll('button')
      .forEach(
        (b, i) =>
          (b.onclick = () => {
            dialog.close();
            row.querySelectorAll('button')[i].click();
          }),
      );
  };
  log.append(row);
}
function tool(t, i) {
  const failed = i === 5,
    running = i === 7 && busy;
  return (
    '<details class="tool" data-tool="' +
    i +
    '"><summary title="' +
    esc(t[2]) +
    '"><span class="' +
    (failed ? 'bad' : running ? 'active' : 'good') +
    '">' +
    icon(failed ? 'CircleAlert' : running ? 'Terminal' : 'Check') +
    '</span><b>' +
    t[0] +
    '</b> ' +
    t[1] +
    (failed
      ? ' <span class="bad">Failed</span>'
      : running
        ? ' <span class="active" id="elapsed"></span>'
        : '') +
    '</summary><div><div class="line"><button data-action="input">Input</button><button data-action="output" aria-pressed="true">Output</button><span class="grow"></span><button data-action="format" aria-pressed="false">Raw</button></div><pre>' +
    esc(i === 7 && !busy ? '2 tests passed' : t[3]) +
    '</pre></div></details>'
  );
}
function work() {
  const folded = !busy || $('compact').checked;
  const steps = tools.map(tool);
  const edit = '<b>composer.ts</b> 2 edits <span class="good">+2</span><span class="bad">-1</span>';
  const change = $('side').checked
    ? '<button data-action="diff">' + icon('PanelRight') + edit + '</button>'
    : '<details open class="tool"><summary>' +
      icon('FilePenLine') +
      edit +
      '</summary>' +
      diff +
      '</details>';
  const thinking =
    $('agent').selectedIndex === 2
      ? ''
      : '<details class="tool"><summary>' +
        icon('BrainCircuit') +
        'Thinking <span><span id="thought">Checking when the draft clears…</span></span></summary><div>Check the switch handler and the send callback separately. Only a successful send should clear that session’s entry.</div></details>';
  $('run').innerHTML =
    thinking +
    '<details><summary>' +
    (folded ? '6 steps' : '3 earlier steps') +
    '</summary><div class="rail">' +
    steps.slice(0, 3).join('') +
    (folded ? steps[3] + steps[4] + steps[6] : '') +
    '</div></details>' +
    (folded ? '' : steps[3] + steps[4]) +
    steps[5] +
    change +
    (folded ? '' : steps[6]) +
    steps[7];
  tick();
}
function tick() {
  if (!$('elapsed')) return;
  const seconds = 14 + Math.floor((Date.now() - started) / 1000);
  if ($('thought'))
    $('thought').textContent = [
      'Checking when the draft clears…',
      'Comparing the session keys…',
      'Waiting for the switch test…',
    ][Math.min(2, Math.floor((seconds - 14) / 5))];
  $('elapsed').textContent = seconds + 's' + (seconds >= 120 ? ' / No output for two minutes' : '');
}
setInterval(tick, 1000);
function draw() {
  log.replaceChildren();
  sessions[current].forEach(([q, a], i) => {
    if (i === 96 && $('divider').checked)
      log.insertAdjacentHTML('beforeend', '<div id="divider">Where you left off</div>');
    message(q, true);
    if (current === 1 && $('agent').selectedIndex === 2) {
      log.insertAdjacentHTML(
        'beforeend',
        '<details><summary>4 completed steps</summary><div class="rail"><details class="tool"><summary>Thinking</summary><div>Check the send callback for the success condition.</div></details>' +
          [0, 4, 6].map((i) => tool(tools[i], i)).join('') +
          '</div></details>',
      );
    }
    message(a);
  });
  if (!current) {
    log.insertAdjacentHTML('beforeend', '<div id="run"></div>');
    work();
    if (!busy) {
      message('Fixed **composer.ts**. Both draft tests passed.');
      log.insertAdjacentHTML(
        'beforeend',
        '<button data-action="diff">' + icon('FilePenLine') + 'Edited composer.ts +2 -1</button>',
      );
    }
  }
  state.extra.forEach((t) => message(t, true));
  controls();
  navigation();
  if (!$('search').hidden) search();
}
function navigation() {
  const prompts = [...log.querySelectorAll('.you')];
  $('map').replaceChildren();
  const stride = Math.ceil(prompts.length / 24);
  if (current === 2 && $('rail').checked)
    prompts.forEach((row, i) => {
      if (i % stride) return;
      const b = document.createElement('button');
      b.title = 'Turn ' + (i + 1) + ' / ' + row.dataset.text;
      b.setAttribute('aria-label', b.title);
      b.onclick = () => row.scrollIntoView();
      $('map').append(b);
    });
  scrollBox.onscroll = () => {
    const index = prompts.findLastIndex(
      (r) => r.getBoundingClientRect().bottom <= scrollBox.getBoundingClientRect().top + 2,
    );
    $('sticky').hidden = current !== 2 || index < 0 || !$('banner').checked;
    if (index >= 0) {
      $('sticky').textContent = prompts[index].dataset.text;
      $('sticky').onclick = () => prompts[index].scrollIntoView();
    }
    Array.from($('map').children).forEach((b, i) =>
      b.classList.toggle('current', i === Math.floor(Math.max(0, index) / stride)),
    );
  };
  scrollBox.onscroll();
}
