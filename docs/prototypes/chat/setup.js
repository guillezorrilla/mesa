function change() {
  if (state && !preview) state.draft = draft.value;
  preview = false;
  current = $('scene').selectedIndex;
  state = states[current];
  draft.value = state.draft;
  draw();
  scrollBox.scrollTop = current === 2 ? $('divider')?.offsetTop - 180 || 0 : 0;
}
$('scene').onchange = change;
$('agent').onchange = change;
$('choices').onchange = (e) => {
  if (['rail', 'banner', 'divider'].includes(e.target.id)) $('scene').selectedIndex = 2;
  if (['work', 'edit', 'delivery'].includes(e.target.name)) {
    $('scene').selectedIndex = 0;
    busy = true;
  }
  change();
};
$('reset').onclick = () => {
  $('choices').reset();
  $('scene').selectedIndex = 0;
  busy = true;
  change();
};
$('copyChoices').onclick = () =>
  copy(
    [...$('choices').querySelectorAll('fieldset')]
      .map(
        (f) =>
          f.querySelector('legend').textContent +
          ' - ' +
          [...f.querySelectorAll('input:checked,option:checked')]
            .map((x) => x.closest('label')?.textContent || x.textContent)
            .join(', '),
      )
      .join('\n'),
  );
$('settings').onclick = () => {
  $('options').hidden = !$('options').hidden;
  $('settings').setAttribute('aria-expanded', !$('options').hidden);
};
function theme(dark) {
  document.documentElement.classList.toggle('dark', dark);
  $('theme').innerHTML = icon(dark ? 'Sun' : 'Moon');
}
$('theme').onclick = () => theme(!document.documentElement.classList.contains('dark'));
theme(matchMedia('(prefers-color-scheme: dark)').matches);
if (innerWidth <= 960) $('settings').click();
change();
