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

export function film(name) {
  const bot = name === 'scout';
  const caption = bot
    ? 'Scout opens the commands behind a reply, checks its goals and schedule, then finds a forecast in Chat.'
    : 'Compare two error groups in Cloud logs and choose Fix in session to pick a project.';
  return `<figure class="film" id="watch"><video controls muted playsinline preload="none" poster="/img/${bot ? 'bots' : 'logs'}.webp" aria-label="${caption}" src="/video/${name}.mp4"></video><figcaption>${caption}</figcaption></figure>`;
}
