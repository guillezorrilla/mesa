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
copy?.addEventListener('click', async () => {
  try {
    const text = await (await load(copy.dataset.copy)).text();
    await navigator.clipboard.writeText(text);
    copy.textContent = 'Copied';
  } catch {
    copy.textContent = 'Copy failed. Use Raw Markdown';
  }
  setTimeout(() => {
    copy.textContent = 'Copy Markdown';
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
      if (!query) return hide();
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
      results.textContent = matches.length ? '' : 'No matches. Try a shorter phrase.';
      for (const match of matches.slice(0, 12)) {
        const link = document.createElement('a');
        link.href = match.href;
        link.textContent = match.title;
        const detail = document.createElement('small');
        detail.textContent = match.snippet;
        link.append(detail);
        link.addEventListener('click', hide);
        results.append(link);
      }
    } catch {
      entries = undefined;
      results.textContent = 'Search could not load. Try again or browse the guides.';
    }
  }
  input.addEventListener('input', update);
  input.addEventListener('focus', update);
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
      const next =
        e.target === input
          ? results.firstElementChild
          : e.key === 'ArrowDown'
            ? e.target.nextElementSibling
            : e.target.previousElementSibling;
      (next ?? input).focus();
    }
  });
  document.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      menu.setAttribute('aria-expanded', 'false');
      browse.setAttribute('aria-expanded', 'false');
      input.focus();
      input.select();
    }
    if (e.key === 'Escape' && !results.hidden) {
      input.focus();
      hide();
    }
  });
}
