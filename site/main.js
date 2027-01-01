const menu = document.querySelector('#menu');
const browse = document.querySelector('#browse');
for (const button of [menu, browse]) {
  button?.addEventListener('click', () => {
    button.setAttribute('aria-expanded', String(button.getAttribute('aria-expanded') !== 'true'));
  });
}

const switches = document.querySelectorAll('.switches button');
for (const button of switches) {
  button.addEventListener('click', () => {
    for (const choice of switches) {
      choice.setAttribute('aria-pressed', String(choice === button));
      document.getElementById(choice.getAttribute('aria-controls')).hidden = choice !== button;
    }
  });
}

for (const loop of document.querySelectorAll('.loop')) {
  const source = loop.querySelector('source');
  const button = loop.querySelector('button');
  const motion = matchMedia(source.media);
  function reset() {
    source.media = motion.media;
    button.hidden = false;
    button.textContent = motion.matches ? 'Show still' : 'Play demo';
  }
  button.addEventListener('click', () => {
    const playing = matchMedia(source.media).matches;
    source.media = playing ? 'not all' : 'all';
    button.textContent = playing ? 'Play demo' : 'Show still';
  });
  motion.addEventListener('change', reset);
  reset();
}

for (const link of document.querySelectorAll('.screen')) {
  link.addEventListener('click', (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    const dialog = document.createElement('dialog');
    const close = document.createElement('button');
    close.textContent = 'Close';
    dialog.setAttribute('aria-label', 'Screenshot');
    dialog.append(close, link.querySelector('img').cloneNode());
    dialog.addEventListener('click', () => dialog.close());
    dialog.addEventListener('close', () => dialog.remove());
    document.body.append(dialog);
    dialog.showModal();
  });
}

async function load(url) {
  const response = await fetch(url);
  if (!response.ok) throw Error(response.statusText);
  return response;
}

const copy = document.querySelector('[data-copy]');
const copyLabel = copy?.cloneNode(true);
copy?.addEventListener('click', async () => {
  try {
    const text = await (await load(copy.dataset.copy)).text();
    await navigator.clipboard.writeText(text);
    copy.textContent = 'Copied';
  } catch {
    copy.textContent = 'Copy failed. Use Raw Markdown';
  }
  setTimeout(() => {
    copy.replaceChildren(...copyLabel.cloneNode(true).childNodes);
  }, 3000);
});

const input = document.querySelector('.search input');
const results = document.querySelector('#results');
if (input) {
  const search = input.closest('.search');
  let entries;
  const hide = () => {
    results.hidden = true;
  };
  async function update() {
    if (!input.value.trim()) return hide();
    results.hidden = false;
    results.textContent = 'Searching...';
    try {
      entries ??= load('/docs/search.json').then((response) => response.json());
      const index = await entries;
      const query = input.value.toLowerCase().trim();
      if (!query || results.hidden) return hide();
      const words = query.split(/\s+/);
      const matches = [];
      for (const { title, href, text } of index) {
        const heading = title.toLowerCase();
        const body = text.toLowerCase();
        if (!words.every((word) => heading.includes(word) || body.includes(word))) continue;
        const score = heading.includes(query)
          ? 3
          : words.every((word) => heading.includes(word))
            ? 2
            : body.includes(query)
              ? 1
              : 0;
        const start = Math.max(0, body.indexOf(words[0]) - 36);
        matches.push({ score, title, href, snippet: text.slice(start, start + 125) });
      }
      matches.sort((a, b) => b.score - a.score);
      const guides = matches.filter((m) => !m.href.startsWith('/docs/cli'));
      const commands = matches.filter((m) => m.href.startsWith('/docs/cli'));
      const groups = [
        ['Guides', guides],
        ['CLI commands', commands],
      ];
      if (commands.length && matches[0] === commands[0]) groups.reverse();
      results.textContent = matches.length ? '' : 'No matches. Try a shorter phrase.';
      for (const [label, items] of groups) {
        if (!items.length) continue;
        const heading = document.createElement('b');
        heading.textContent = label;
        results.append(heading);
        for (const match of items.slice(0, 6)) {
          const link = document.createElement('a');
          link.href = match.href;
          link.textContent = match.title;
          const detail = document.createElement('small');
          detail.textContent = match.snippet;
          link.append(detail);
          link.addEventListener('click', hide);
          results.append(link);
        }
      }
    } catch {
      entries = undefined;
      results.textContent = 'Search could not load. Try again or browse the guides.';
    }
  }
  input.addEventListener('input', update);
  input.addEventListener('click', update);
  document.addEventListener('pointerdown', (e) => {
    if (!search.contains(e.target)) hide();
  });
  search.addEventListener('focusout', (e) => {
    if (!search.contains(e.relatedTarget)) hide();
  });
  search.addEventListener('keydown', (e) => {
    if (results.hidden) return;
    if (e.key === 'Enter' && e.target === input) results.querySelector('a')?.click();
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const links = Array.from(results.querySelectorAll('a'));
      const position = links.indexOf(e.target);
      const next = position + (e.key === 'ArrowDown' ? 1 : -1);
      (links[next] ?? input).focus();
    }
  });
  document.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      menu.setAttribute('aria-expanded', 'false');
      browse.setAttribute('aria-expanded', 'false');
      input.focus();
      input.select();
      update();
    }
    if (e.key === 'Escape' && !results.hidden) {
      input.focus();
      hide();
    }
  });
}

const filter = document.querySelector('.filter');
if (filter) {
  const field = filter.querySelector('input');
  const buttons = filter.querySelectorAll('button');
  let category = 'All';
  function apply() {
    const query = field.value.trim().toLowerCase();
    let count = 0;
    for (const release of document.querySelectorAll('.history article')) {
      const version = release.querySelector('h2').textContent.toLowerCase();
      let found = false;
      for (const group of release.querySelectorAll('[data-kind]')) {
        group.hidden =
          (category !== 'All' && group.dataset.kind !== category) ||
          !(version.includes(query) || group.textContent.toLowerCase().includes(query));
        if (!group.hidden) found = true;
      }
      for (const notes of release.querySelectorAll('.launch details'))
        notes.open = Boolean(query) && notes.textContent.toLowerCase().includes(query);
      for (const total of release.querySelectorAll('[data-count]')) {
        total.hidden = category !== 'All' && total.dataset.count !== category;
      }
      release.hidden = !found;
      if (found) release.querySelector('details').open = count++ === 0 || Boolean(query);
    }
    document.querySelector('#empty').hidden = count > 0;
  }
  field.addEventListener('input', apply);
  for (const button of buttons)
    button.addEventListener('click', () => {
      category = button.textContent;
      for (const item of buttons) item.setAttribute('aria-pressed', String(button === item));
      apply();
    });
}

const outline = document.querySelector('.outline');
if (outline) {
  const headings = [...document.querySelectorAll('.docs article h2[id]')];
  let current;
  const mark = () => {
    const heading = headings.findLast((h) => h.getBoundingClientRect().top <= 120);
    if (heading === current) return;
    current = heading;
    outline.querySelector('[aria-current]')?.removeAttribute('aria-current');
    if (!heading) return;
    const link = outline.querySelector('a[href="#' + heading.id + '"]');
    link?.setAttribute('aria-current', 'location');
    if (
      link &&
      link.offsetParent &&
      (link.offsetTop < outline.scrollTop ||
        link.offsetTop + link.offsetHeight > outline.scrollTop + outline.clientHeight)
    ) {
      outline.scrollTop = link.offsetTop - outline.clientHeight / 2;
    }
  };
  document.addEventListener('scroll', mark, { passive: true });
  mark();
}
