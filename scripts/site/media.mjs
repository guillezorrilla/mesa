import { createRequire } from 'node:module';

// Use the same icons as the desktop, rendered at build time.
const require = createRequire(new URL('../../apps/desktop/package.json', import.meta.url));
const { createElement } = require('react');
const { renderToStaticMarkup } = require('react-dom/server');
const icons = require('lucide-react');
export function icon(name, size = 18) {
  return renderToStaticMarkup(
    createElement(icons[name], { size, strokeWidth: 1.7, 'aria-hidden': true }),
  );
}

const demos = {
  bots: [
    'scout',
    "Inspect the commands behind a reply, check the bot's goals and schedule, then find a forecast in Chat.",
  ],
  logs: [
    'investigate',
    'Compare two error groups in Cloud logs and choose Fix in session to pick a project.',
  ],
};

export function demo(shot, priority = false) {
  const [name, caption] = demos[shot];
  return `<div class="loop">
  <a class="screen" href="/img/${shot}.webp" aria-label="Enlarge still image. ${caption}"><picture>
  <source media="(prefers-reduced-motion: no-preference)" srcset="/demo/${name}.gif">
  <img ${priority ? 'fetchpriority="high"' : 'loading="lazy"'} src="/img/${shot}.webp" alt="${caption}">
  </picture></a>
  <button type="button" hidden>Show still</button></div>`;
}

export function walkthrough(shot) {
  return `<figure class="walkthrough" id="watch">${demo(shot)}<figcaption>${demos[shot][1]}</figcaption></figure>`;
}
