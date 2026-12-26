function append(text) {
  draft.hidden = false;
  $('collapse').textContent = 'Collapse';
  draft.value += (draft.value ? '\n' : '') + text;
  draft.focus();
}
function controls() {
  const running = !preview && !current && busy,
    agent = $('agent').selectedIndex;
  $('progress').innerHTML = preview
    ? '<button data-action="back">Return to original</button>'
    : current
      ? ''
      : '<details><summary>' +
        (busy ? '2 of 3 completed / Verify draft recovery' : '3 of 3 completed') +
        '</summary><ol><li>Reproduce the reset</li><li>Isolate drafts by session</li><li>Verify draft recovery</li></ol></details><button data-action="finish">' +
        (busy ? 'Finish run' : 'Replay run') +
        '</button>';
  $('send').innerHTML = icon('ArrowUp') + (running ? 'Queue' : 'Send');
  $('steer').hidden = !running || agent === 2 || $('queueOnly').checked;
  $('hint').textContent = running
    ? [
        'Steer now or queue for the next turn.',
        'Claude picks up steering at a turn boundary.',
        'Antigravity receives messages after this turn.',
      ][agent]
    : 'Enter to send, Shift+Enter for a new line';
  if (running && $('queueOnly').checked)
    $('hint').textContent = 'Queued messages wait for this turn to finish.';
  $('files').innerHTML = state.files
    .map((name, i) => '<button data-file="' + i + '">' + esc(name) + icon('X') + '</button>')
    .join('');
  $('files').innerHTML += state.pastes
    .map(
      (text, i) =>
        '<button data-paste="' +
        i +
        '" title="Expand paste">Paste #' +
        (i + 1) +
        ' / ' +
        text.split('\n').length +
        ' lines</button>',
    )
    .join('');
  $('stash').title = state.stash ? 'Restore draft' : 'Stash draft (⌘S)';
  $('stash').setAttribute('aria-pressed', !!state.stash);
  $('queue').innerHTML =
    state.queue.length && !$('stack').checked
      ? '<button data-action="expand">' + state.queue.length + ' queued</button>'
      : state.queue
          .map(
            (t, i) =>
              '<div class="line" data-item="' +
              i +
              '"><span class="grow">' +
              (i + 1) +
              '. ' +
              esc(t) +
              '</span>' +
              ($('steer').hidden ? '' : button('ArrowUp', 'Steer now', 'promote')) +
              button('SquarePen', 'Edit queued message', 'revise') +
              button('X', 'Cancel queued message', 'cancel') +
              '</div>',
          )
          .join('');
  $('saved').innerHTML = state.pins.size ? '' : 'Pin a message to find it here.';
  for (const text of state.pins) {
    const b = document.createElement('button');
    b.textContent = text;
    b.onclick = () => {
      $('saved').hidePopover();
      [...log.querySelectorAll('article')]
        .find((r) => r.dataset.text === text)
        ?.scrollIntoView({ block: 'center' });
    };
    $('saved').append(b);
  }
}
function send(steer = false) {
  const text = [draft.value, ...state.pastes, ...state.files.map((n) => '[' + n + ']')]
    .filter(Boolean)
    .join('\n');
  if (!text.trim()) {
    draft.focus();
    return;
  }
  state.history.push(text);
  state.cursor = state.history.length;
  draft.value = '';
  state.files = [];
  state.pastes = [];
  if (!preview && !current && busy && !steer) state.queue.push(text);
  else {
    state.extra.push(steer ? 'Steered / ' + text : text);
    message(state.extra.at(-1), true);
    navigation();
    scrollBox.scrollTop = scrollBox.scrollHeight;
  }
  controls();
}
$('send').onclick = () => send();
$('steer').onclick = () => send(true);
$('stash').onclick = () => {
  if (!draft.value && !state.stash && !state.pastes.length) return notice('Type a draft first');
  if (state.pastes.length) {
    draft.value = [draft.value, ...state.pastes].filter(Boolean).join('\n');
    state.pastes = [];
  }
  const previous = state.stash;
  state.stash = draft.value;
  draft.value = previous;
  notice(previous ? 'Draft restored' : 'Draft stashed');
  controls();
};
$('collapse').onclick = () => {
  draft.hidden = !draft.hidden;
  $('collapse').textContent = draft.hidden ? 'Expand' : 'Collapse';
};
$('attach').onclick = () => $('upload').click();
function files(list) {
  state.files.push(...Array.from(list, (f) => f.name));
  controls();
}
$('upload').onchange = (e) => {
  files(e.target.files);
  e.target.value = '';
};
$('composer').ondragover = (e) => e.preventDefault();
$('composer').ondrop = (e) => {
  e.preventDefault();
  files(e.dataTransfer.files);
};
draft.onpaste = (e) => {
  if (e.clipboardData.files.length) {
    e.preventDefault();
    files(e.clipboardData.files);
    return;
  }
  const text = e.clipboardData.getData('text/plain');
  if (text.split('\n').length >= 8 && !draft.value.slice(draft.selectionEnd)) {
    e.preventDefault();
    draft.setRangeText('', draft.selectionStart, draft.selectionEnd, 'end');
    state.pastes.push(text);
    controls();
  }
};
draft.onkeydown = (e) => {
  if (e.isComposing) return;
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    send();
  }
  if (
    ['ArrowUp', 'ArrowDown'].includes(e.key) &&
    state.history.length &&
    (!draft.value || draft.value === state.history[state.cursor])
  ) {
    e.preventDefault();
    state.cursor = Math.max(
      0,
      Math.min(state.history.length, state.cursor + (e.key === 'ArrowUp' ? -1 : 1)),
    );
    draft.value = state.history[state.cursor] || '';
  }
};
