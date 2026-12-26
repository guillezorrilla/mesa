document.onclick = (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  if (b.dataset.paste) {
    append(state.pastes.splice(+b.dataset.paste, 1)[0]);
    controls();
    return;
  }
  if (b.dataset.file) {
    state.files.splice(+b.dataset.file, 1);
    controls();
    return;
  }
  const action = b.dataset.action;
  if (!action) return;
  const row = b.closest('article'),
    text = row?.dataset.text,
    index = +b.closest('[data-item]')?.dataset.item;
  if (action === 'finish') {
    busy = !busy;
    started = Date.now();
    if (!busy) state.extra.push(...state.queue.splice(0));
    draw();
    scrollBox.scrollTop = scrollBox.scrollHeight;
  }
  if (action === 'expand') {
    $('stack').checked = true;
    controls();
  }
  if (action === 'promote') {
    state.extra.push('Steered / ' + state.queue.splice(index, 1)[0]);
    message(state.extra.at(-1), true);
    controls();
    scrollBox.scrollTop = scrollBox.scrollHeight;
  }
  if (action === 'cancel') {
    state.queue.splice(index, 1);
    controls();
  }
  if (action === 'revise') {
    modal(
      '<h2>Edit queued message</h2><textarea rows="4" aria-label="Edit message"></textarea><button class="primary">Save</button>',
    );
    const input = $('panel').querySelector('textarea');
    input.value = state.queue[index];
    $('panel').querySelector('button').onclick = () => {
      if (!input.value.trim()) return;
      state.queue[index] = input.value;
      dialog.close();
      controls();
    };
  }
  if (action === 'diff') modal('<h2>composer.ts</h2>' + diff, true);
  if (['input', 'output', 'format'].includes(action)) {
    const tool = b.closest('details'),
      data = tools[tool.dataset.tool];
    if (action === 'format')
      b.setAttribute('aria-pressed', b.getAttribute('aria-pressed') !== 'true');
    else
      tool
        .querySelectorAll('button:not([data-action=format])')
        .forEach((x) => x.setAttribute('aria-pressed', x === b));
    const input = tool.querySelector('[data-action=input]').getAttribute('aria-pressed') === 'true';
    const value = input ? data[2] : data === tools[7] && !busy ? '2 tests passed' : data[3];
    tool.querySelector('pre').textContent =
      tool.querySelector('[data-action=format]').getAttribute('aria-pressed') === 'true'
        ? JSON.stringify({ [input ? 'input' : 'output']: value })
        : value;
  }
  if (action === 'copy') copy(text);
  if (action === 'rich') copy(text, renderText(text));
  if (action === 'raw') {
    const raw = b.getAttribute('aria-pressed') !== 'true';
    b.setAttribute('aria-pressed', raw);
    row.querySelector('.body').innerHTML = raw ? esc(text) : renderText(text);
  }
  if (action === 'quote') append('> ' + text.replaceAll('\n', '\n> ') + '\n');
  if (action === 'pin') {
    if (!state.pins.delete(text)) state.pins.add(text);
    b.setAttribute('aria-pressed', state.pins.has(text));
    controls();
  }
  if (action === 'fork' || action === 'edit') {
    const choice = $('branch').selectedIndex;
    modal(
      '<h2>Continue from this message</h2><p>' +
        esc(text) +
        '</p><p>Preview only. Your original conversation is preserved.</p>' +
        (choice !== 1 ? '<button class="primary">Fork from here</button>' : '') +
        (choice !== 0 ? '<button>Rewind here</button>' : ''),
    );
    $('panel')
      .querySelectorAll('button')
      .forEach(
        (x) =>
          (x.onclick = () => {
            dialog.close();
            if (!preview) {
              state.draft = draft.value;
              state = structuredClone(state);
              state.queue = [];
              state.files = [];
              state.pastes = [];
              preview = true;
              draft.value = '';
              controls();
            }
            let next = row.nextElementSibling;
            while (next) {
              const following = next.nextElementSibling;
              next.remove();
              next = following;
            }
            if (action === 'edit') {
              append(text);
              row.remove();
            }
            $('progress').innerHTML =
              '<button data-action="back">' + x.textContent + ' / Return to original</button>';
            navigation();
          }),
      );
  }
  if (action === 'back') change();
};
let matches = [],
  position = 0;
function search(step = 0) {
  if (!step) {
    log.querySelectorAll('mark').forEach((m) => m.replaceWith(m.textContent));
    log.normalize();
    matches = [];
    const q = $('query').value;
    if (q)
      log.querySelectorAll('.body,summary,pre').forEach((node) => {
        const walk = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
        const nodes = [];
        while (walk.nextNode()) nodes.push(walk.currentNode);
        for (let n of nodes) {
          const pattern = new RegExp(q.replace(/[.*+?^\${}()|[\]\\]/g, '\\$&'), 'iu');
          let match;
          while ((match = pattern.exec(n.data))) {
            const hit = n.splitText(match.index);
            n = hit.splitText(match[0].length);
            const mark = document.createElement('mark');
            hit.replaceWith(mark);
            mark.append(hit);
            matches.push(mark);
          }
        }
      });
    position = 0;
  }
  if (matches.length) {
    matches[position].classList.remove('hit');
    position = (position + step + matches.length) % matches.length;
    const hit = matches[position];
    hit.classList.add('hit');
    for (let n = hit.parentElement; n; n = n.parentElement)
      if (n.tagName === 'DETAILS') n.open = true;
    hit.scrollIntoView({ block: 'center' });
  }
  $('count').textContent = matches.length ? position + 1 + ' of ' + matches.length : '0 matches';
}
$('find').onclick = () => {
  $('search').hidden = false;
  $('query').focus();
  $('query').select();
};
$('close').onclick = () => {
  $('search').hidden = true;
  $('query').value = '';
  search();
};
$('query').oninput = () => search();
$('next').onclick = () => search(1);
$('prev').onclick = () => search(-1);
document.onkeydown = (e) => {
  if (dialog.open) return;
  if ((e.metaKey || e.ctrlKey) && ['s', 'f'].includes(e.key)) {
    e.preventDefault();
    $(e.key === 's' ? 'stash' : 'find').click();
  }
  if (e.key === 'Escape') {
    $('close').click();
    $('selection').hidePopover();
  }
  if (e.target === $('query') && e.key === 'Enter') search(e.shiftKey ? -1 : 1);
};
log.onclick = (e) => {
  selected = getSelection().toString().trim();
  if (!selected || e.target.closest('button')) return;
  e.stopPropagation();
  const menu = $('selection');
  menu.style.left = Math.min(e.clientX, innerWidth - 150) + 'px';
  menu.style.top = Math.max(0, e.clientY - 48) + 'px';
  menu.showPopover();
};
$('selection').onclick = (e) =>
  append('> ' + selected + '\n' + (e.target.textContent === 'Ask' ? 'Can you explain this?' : ''));
document.addEventListener('click', () => $('selection').hidePopover());
