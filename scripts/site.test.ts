import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const read = (file: string) => readFileSync(file, 'utf8');

test('published pages, screenshots and docs search results link to existing destinations', () => {
  const pages = new Map<string, string>();
  for (const file of readdirSync('site', { recursive: true, encoding: 'utf8' })) {
    if (file.endsWith('.html')) {
      pages.set(file === 'index.html' ? '/' : '/' + file.slice(0, -5), read('site/' + file));
    }
  }
  const check = (href: string, from: string) => {
    const url = new URL(href, 'https://mesaai.dev' + from);
    if (url.origin !== 'https://mesaai.dev') return;
    const page = pages.get(url.pathname);
    const source = from + ' -> ' + href;
    if (page === undefined) expect(existsSync('site' + url.pathname), source).toBe(true);
    if (url.hash) expect(page, source).toContain('id="' + url.hash.slice(1) + '"');
  };
  for (const [path, page] of pages) {
    for (const [, href] of page.matchAll(/(?:href|src|srcset)="([^"]+)"/g)) check(href, path);
  }
  for (const [, href] of read('README.md').matchAll(/https:\/\/mesaai\.dev(\/[^)"\s]*)/g))
    check(href, '/');
  for (const [demo, feature] of [
    ['scout', '/bots'],
    ['investigate', '/features/logs'],
  ]) {
    const gif = '/demo/' + demo + '.gif';
    const source = '<source media="(prefers-reduced-motion: no-preference)" srcset="' + gif + '">';
    for (const path of ['/', feature]) expect(pages.get(path), path).toContain(source);
    const data = readFileSync('site' + gif);
    expect(data.subarray(0, 6).toString()).toBe('GIF89a');
    // The Netscape loop extension uses zero for infinite playback.
    expect(data.includes('NETSCAPE2.0\x03\x01\x00\x00')).toBe(true);
  }
  const results = JSON.parse(read('site/docs/search.json'));
  for (const { href } of results) check(href, '/docs');
  expect(results).toContainEqual(
    expect.objectContaining({ href: '/docs/cli#mesa-slack-manifest' }),
  );
  // A tagged build also carries the pending release, which cannot have a public page yet.
  const archive = execFileSync('git', ['show', 'HEAD:CHANGELOG.md'], { encoding: 'utf8' });
  for (const [, version] of archive.matchAll(/^## (\S+) - /gm)) {
    expect(pages.get('/changelog')).toContain('href="/changelog/' + version + '"');
  }
});

test('a feature built over many notes is one entry in the changelog, with its notes folded', () => {
  const [, feature, rest] = read('site/changelog/1.9.0.html').split(/(?=<section data-kind=)/);
  expect(feature).toContain('data-kind="New feature"');
  expect(feature.match(/class="launch"/g)).toHaveLength(1);
  expect(feature).toContain('<b>API Studio');
  expect(rest).toContain('data-kind="New"');
  expect(rest).not.toContain('API Studio');
});

test('each guide is reachable in the sidebar and each CLI command has a search result', () => {
  const sidebar = read('site/docs.html').split('id="chapters"')[1].split('</nav>')[0];
  for (const file of readdirSync('site/docs').filter((f) => f.endsWith('.md'))) {
    const path = file === 'start.md' ? '/docs' : '/docs/' + file.slice(0, -3);
    expect(sidebar).toContain('href="' + path + '"');
    expect(read('site' + path + '.html')).toContain('data-copy="/docs/' + file + '"');
  }
  const entries: { href: string }[] = JSON.parse(read('site/docs/search.json'));
  const indexed = new Set(entries.map((e) => e.href));
  const commands = read('site/docs/cli.md').match(/^### /gm) ?? [];
  const headings = [...read('site/docs/cli.html').matchAll(/<h3 id="([^"]+)"/g)];
  expect(headings.length).toBeGreaterThan(0);
  expect(headings).toHaveLength(commands.length);
  for (const [, id] of headings) expect(indexed.has('/docs/cli#' + id), id).toBe(true);
});
