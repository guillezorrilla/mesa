import { changelog } from '../release/release.mjs';
import { catalog } from '../release/remote.mjs';
import { htmlEscape, md, page } from './layout.mjs';
import { icon } from './media.mjs';

const labels = { Added: 'New', Features: 'New', Fixes: 'Fixed', 'Breaking changes': 'Breaking' };
const symbols = {
  New: 'Plus',
  Changed: 'RefreshCw',
  Removed: 'Minus',
  Fixed: 'Wrench',
  Performance: 'Gauge',
  Breaking: 'TriangleAlert',
};
const categories = new Set();
const feed = changelog(catalog())
  .split(/^## /m)
  .slice(1)
  .map((section, i) => {
    const [heading, ...lines] = section.split('\n');
    const [version, date] = heading.split(' - ');
    if (!/^\d+\.\d+\.\d+(-beta\.\d+)?$/.test(version) || !/^\d{4}-\d{2}-\d{2}$/.test(date))
      throw Error(heading);
    const path = '/changelog/' + version;
    const notes = lines
      .join('\n')
      .replace(/ See \[Mesa 0\.1\.0\].*$/m, '')
      .trim();
    const totals = [];
    const groups = notes
      .split(/^(?=### )/m)
      .map((text) => {
        const [, raw] = text.match(/^### (.+)/) ?? [];
        const label = htmlEscape(labels[raw] ?? raw ?? 'Other');
        categories.add(label);
        const count = text.match(/^- /gm)?.length ?? 1;
        totals.push(`<span data-count="${label}">${count} ${label.toLowerCase()}</span>`);
        const body = text
          .replace(/^### .*\n/, '')
          .replace(/ \(#(\d+)\)$/gm, ' [#$1](https://github.com/guillezorrilla/mesa/pull/$1)');
        return `<section data-kind="${label}"><h3>${icon(symbols[label] ?? 'Layers', 15)}${label}</h3>${md.render(body)}</section>`;
      })
      .join('');
    const published = `<time datetime="${date}">${new Date(date).toLocaleDateString('en-US', { timeZone: 'UTC', year: 'numeric', month: 'short', day: 'numeric' })}</time>`;
    page(
      path,
      'Mesa ' + version,
      'Release notes for Mesa ' + version,
      `<article class="wrap release"><a href="/changelog">All releases</a><h1>Mesa ${version}</h1>${published}<div class="changes">${groups.replaceAll('<h3>', '<h2>').replaceAll('</h3>', '</h2>')}</div></article>`,
    );
    return `<article id="v${version}"><div><h2><a href="${path}">Mesa ${version}</a></h2>${published}</div><details class="changes" ${i === 0 ? 'open' : ''}><summary>${totals.join('')}${icon('ChevronDown')}</summary>${groups}<a href="${path}">Full release notes</a></details></article>`;
  });
page(
  '/changelog',
  'Changelog',
  'Release notes for every version of Mesa.',
  `<div class="wrap history"><h1>Changelog</h1><div class="filter"><label>Find a release<input type="search" placeholder="Search releases" aria-label="Search releases"></label>${['All', ...categories].map((label) => `<button type="button" aria-pressed="${label === 'All'}">${label}</button>`).join('')}</div><p id="empty" hidden>No releases match these filters.</p>${feed.join('')}</div>`,
);
console.log(`Built ${feed.length} releases.`);
