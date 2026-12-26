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
    for (const [, href] of page.matchAll(/(?:href|src)="([^"]+)"/g)) check(href, path);
  }
  const results = JSON.parse(read('site/docs/search.json'));
  for (const { href } of results) check(href, '/docs');
  expect(results).toContainEqual(
    expect.objectContaining({ href: '/docs/cli#mesa-slack-manifest' }),
  );
  for (const [, version] of read('CHANGELOG.md').matchAll(/^## (\S+) - /gm)) {
    expect(pages.get('/changelog')).toContain('href="/changelog/' + version + '"');
  }
});
