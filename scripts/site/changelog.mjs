import { changelog } from '../release/notes.mjs';
import { catalog } from '../release/remote.mjs';
import { launches } from './launches.mjs';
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
const categories = new Set(['New feature']);
const linked = (text) =>
  md.render(
    text.replace(/ \(#(\d+)\)$/gm, ' [#$1](https://github.com/guillezorrilla/mesa/pull/$1)'),
  );
/** A release's new features, each with its own notes, and the notes left over. */
function split(version, notes) {
  const taken = (launches[version] ?? []).map((launch) => ({ ...launch, lines: [] }));
  const rest = notes.split('\n').filter((line) => {
    const note = line.match(/^- (.*)/)?.[1];
    const launch = note && taken.find((f) => f.notes.test(note) && !f.except?.test(note));
    launch?.lines.push(line);
    return !launch;
  });
  for (const { name, lines } of taken)
    if (!lines.length) throw Error(`No notes for ${name} in ${version}`);
  return { taken, rest: rest.join('\n').replace(/^### .*\n\s*(?=### |$(?![\s\S]))/gm, '') };
}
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
    const { taken, rest } = split(version, notes);
    const totals = taken.length
      ? [
          `<span data-count="New feature">${taken.length} new feature${taken.length > 1 ? 's' : ''}</span>`,
        ]
      : [];
    const label = taken.length > 1 ? 'New features' : 'New feature';
    const features = taken.length
      ? `<section data-kind="New feature"><h3>${icon('Sparkles', 15)}${label}</h3>${taken
          .map(
            ({ name, beta, summary, href, lines }) =>
              `<div class="launch"><b>${name}${beta ? '<small>Beta</small>' : ''}</b><p>${summary}</p><a href="${href}">${name.length > 20 ? 'See how it works' : `See ${name}`}</a><details><summary>${lines.length > 1 ? `All ${lines.length} notes` : 'The full note'}${icon('ChevronDown', 15)}</summary>${linked(lines.join('\n'))}</details></div>`,
          )
          .join('')}</section>`
      : '';
    const groups = rest
      .split(/^(?=### )/m)
      .filter((text) => text.trim())
      .map((text) => {
        const [, raw] = text.match(/^### (.+)/) ?? [];
        const label = htmlEscape(labels[raw] ?? raw ?? 'Other');
        categories.add(label);
        const count = text.match(/^- /gm)?.length ?? 1;
        totals.push(`<span data-count="${label}">${count} ${label.toLowerCase()}</span>`);
        const body = text.replace(/^### .*\n/, '');
        return `<section data-kind="${label}"><h3>${icon(symbols[label] ?? 'Layers', 15)}${label}</h3>${linked(body)}</section>`;
      })
      .join('');
    const published = `<time datetime="${date}">${new Date(date).toLocaleDateString('en-US', { timeZone: 'UTC', year: 'numeric', month: 'short', day: 'numeric' })}</time>`;
    page(
      path,
      'Mesa ' + version,
      'Release notes for Mesa ' + version,
      `<article class="wrap release"><a href="/changelog">All releases</a><h1>Mesa ${version}</h1>${published}<div class="changes">${(features + groups).replaceAll('<h3>', '<h2>').replaceAll('</h3>', '</h2>')}</div></article>`,
    );
    return `<article id="v${version}"><div><h2><a href="${path}">Mesa ${version}</a></h2>${published}</div><details class="changes" ${i === 0 ? 'open' : ''}><summary>${totals.join('')}${icon('ChevronDown')}</summary>${features}${groups}<a href="${path}">Full release notes</a></details></article>`;
  });
page(
  '/changelog',
  'Changelog',
  'Release notes for every version of Mesa.',
  `<div class="wrap history"><h1>Changelog</h1><div class="filter"><label>Find a release<input type="search" placeholder="Search releases" aria-label="Search releases"></label>${['All', ...categories].map((label) => `<button type="button" aria-pressed="${label === 'All'}">${label}</button>`).join('')}</div><p id="empty" hidden>No releases match these filters.</p>${feed.join('')}</div>`,
);
console.log(`Built ${feed.length} releases.`);
