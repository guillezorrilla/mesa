// The share page (site/share, ADR-0041): what it opens, and that a hostile share stays text.
import { createCipheriv, randomBytes } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { isShareLink } from '@mesa/core/browser';
import { Window } from 'happy-dom';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';

const SITE = new URL('../site/', import.meta.url).pathname;
const load = (name: string) => import(join(SITE, 'share', name));
const ID = 'k3Vt9QxBw7_harbor-tide';
const HASH = `#${'A'.repeat(43)}`;

let window: Window;
beforeAll(() => {
  window = new Window({ url: 'https://mesaai.dev/s/x' });
  vi.stubGlobal('document', window.document);
});
beforeEach(() => {
  window.document.body.innerHTML = '';
});

const BUNDLE = {
  version: 1,
  title: 'Mend the net',
  project: 'harbor',
  agent: 'claude',
  model: null,
  startedAt: null,
  endedAt: null,
  turns: 1,
  older: false,
  messages: [{ from: 'you', at: null, text: 'Mend it' }],
  diff: null,
};

/** A bundle sealed as rust/mesa-core/src/sessions/share/seal/mod.rs seals it. */
function sealed(plain: string | Buffer, aad = 'mesa-share-v1') {
  const [key, nonce] = [randomBytes(32), randomBytes(12)];
  const cipher = createCipheriv('aes-256-gcm', key, nonce).setAAD(Buffer.from(aad));
  const text = Buffer.concat([cipher.update(gzipSync(plain)), cipher.final()]);
  return {
    key: key.toString('base64url'),
    bytes: new Uint8Array(Buffer.concat([nonce, text, cipher.getAuthTag()])),
  };
}

test('a sealed share opens with its key alone', async () => {
  const { opened } = await load('open.js');
  const { key, bytes } = sealed(JSON.stringify({ ...BUNDLE, hook: 'x' }));
  const read = await opened(bytes, key);
  expect(read).toMatchObject({ title: 'Mend the net', model: '', patch: '', files: [] });
  expect(read).not.toHaveProperty('hook');
  const other = (key[0] === 'A' ? 'B' : 'A') + key.slice(1);
  await expect(opened(bytes, other)).rejects.toThrow('does not open');
  await expect(opened(bytes.with(40, (bytes[40] ?? 0) ^ 1), key)).rejects.toThrow('does not open');
  const strange = sealed(JSON.stringify(BUNDLE), 'mesa-share-v2');
  await expect(opened(strange.bytes, strange.key)).rejects.toThrow('does not open');
});

test('a request link offers explicit review in Mesa without exposing a command or a session', async () => {
  const { opened, bundle } = await load('open.js');
  const { requestView } = await load('request.js');
  const request = { method: 'POST', url: '{{baseUrl}}/{{route1}}' };
  const item = { request, name: '<img src=untrusted>' };
  const share = { version: 3, kind: 'apiRequest', template: { item: [item] } };
  const { key, bytes } = sealed(JSON.stringify(share));
  const read = await opened(bytes, key);
  expect(read).toEqual({ kind: 'apiRequest', method: 'POST' });
  const open = vi.fn();
  const view = requestView(read.method, open, vi.fn());
  expect(view.textContent).toContain('Shared POST request');
  expect(view.textContent).not.toMatch(/Continue|untrusted|--from-share/);
  expect(view.querySelector('img')).toBeNull();
  expect(open).not.toHaveBeenCalled();
  view.querySelector('button').click();
  expect(open).toHaveBeenCalledOnce();
  for (const items of [[], [item, item], [{ request: { ...request, method: '<img>' } }]])
    expect(() => bundle(JSON.stringify({ ...share, template: { item: items } }))).toThrow(
      'cannot be read',
    );
});

test('a newer, a broken and a huge share each say so', async () => {
  const { opened } = await load('open.js');
  const says = async (plain: string | Buffer) => {
    const { key, bytes } = sealed(plain);
    return opened(bytes, key).then(
      () => 'opened',
      (why: Error) => why.message,
    );
  };
  expect(await says(JSON.stringify({ version: 2 }))).toContain('newer Mesa');
  // The app may be new enough where the page is not; for a wrong key it is no help.
  const newer = sealed(JSON.stringify({ version: 2 }));
  await expect(opened(newer.bytes, newer.key)).rejects.toMatchObject({ app: true });
  await expect(opened(newer.bytes, 'A'.repeat(43))).rejects.toMatchObject({ app: false });
  expect(await says('{')).toContain('cannot be read');
  expect(await says('[]')).toContain('cannot be read');
  expect(await says(Buffer.alloc(20_000_001, 32))).toContain('too big');
});

test('a share for one company names it, and is not called broken', async () => {
  const { opened } = await load('open.js');
  const says = async (name: unknown) => {
    const layer = { version: 2, company: 'c'.repeat(22), name, sealed: 'AAAA' };
    const { key, bytes } = sealed(JSON.stringify(layer));
    return opened(bytes, key).catch((why: unknown) => why);
  };
  expect(await says('Larkfield')).toMatchObject({
    message: 'This session is for people at Larkfield',
    detail: expect.stringContaining('Open it in Mesa on your work Mac'),
    app: true,
  });
  for (const none of [null, '', 7, { a: 1 }])
    expect(await says(none)).toMatchObject({
      message: 'This session is for people in one company',
    });
  const long = (await says(`Cove\n${'x'.repeat(900)}`)) as Error;
  expect(long.message.length).toBeLessThan(120);
});

test('a store that refuses or is away has its own words', async () => {
  const { fetched } = await load('open.js');
  const says = (status: number, body: unknown, share = {}) =>
    fetched({ fetch: 'https://store.example', ...share }, async () =>
      status ? new Response(JSON.stringify(body), { status }) : Promise.reject(new TypeError()),
    ).then(
      () => 'fetched',
      (why: Error) => why.message,
    );
  expect(await says(404, { error: 'unknown_share' })).toContain('gone');
  expect(await says(503, { error: 'sharing_off' })).toContain('turned off');
  expect(await says(503, { error: 'not_configured' })).toContain('not open yet');
  expect(await says(429, { error: 'rate_limited' })).toContain('Too many');
  expect(await says(0, undefined)).toContain('cannot be reached');
  const own = { host: 'tides.example.com', expires: Date.now() + 1000 };
  expect(await says(403, '<Error/>', own)).toContain('gone');
  expect(await says(200, '', { ...own, expires: Date.now() - 1 })).toContain('gone');
  const big = new Uint8Array(1_000_001);
  await expect(fetched({ fetch: 'x' }, async () => new Response(big))).rejects.toThrow('too big');
});

const SIGNED = (host = 'acct.r2.example.com', path = 'tides/mesa-shares/') =>
  'https://' +
  host +
  '/' +
  path +
  ID +
  '?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=KEYID%2F20261221%2Fauto%2Fs3%2Faws4_request' +
  '&X-Amz-Date=20261221T100000Z&X-Amz-Expires=604800&X-Amz-SignedHeaders=host&X-Amz-Signature=' +
  'a'.repeat(64);
const own = (address: string) => ({
  pathname: '/b',
  search: '',
  hash: `${HASH}.${Buffer.from(address).toString('base64url')}`,
});

test('an address is a whole share link or none', async () => {
  const { shareAt } = await load('link.js');
  const mesa = { pathname: `/s/${ID}`, search: '', hash: HASH };
  expect(shareAt(mesa)).toMatchObject({
    id: ID,
    app: `mesa://share/${ID}${HASH}`,
  });
  expect(shareAt(own(SIGNED()))).toMatchObject({
    id: ID,
    host: 'acct.r2.example.com',
    expires: Date.parse('2026-12-28T10:00:00Z'),
    fetch: SIGNED(),
    app: `mesa://bucket${own(SIGNED()).hash}`,
  });
  for (const bad of [
    { ...mesa, search: '?store=evil.example' },
    { ...mesa, hash: `${HASH}B` },
    { ...mesa, hash: '' },
    { ...mesa, pathname: `/s/../${ID}` },
    { ...own(SIGNED()), hash: `${own(SIGNED()).hash}=` },
    own(SIGNED().replace('https:', 'http:')),
    own(SIGNED('user@evil.example')),
    own(SIGNED('127.0.0.1')),
    own(SIGNED('localhost')),
    own(SIGNED('evil.example', '../')),
    own(`${SIGNED()}&x=1`),
    own(SIGNED().replace('604800', '604801')),
    own('javascript:alert(1)'),
  ])
    expect(shareAt(bad), JSON.stringify(bad)).toBeUndefined();
});

test("a bucket that does not name this page's address is read at the one from before, once", async () => {
  const { elsewhere } = await load('link.js');
  const { fetched, Unreached } = await load('open.js');
  const away = fetched({ fetch: 'x', host: 'tides.example.com' }, () =>
    Promise.reject(new Error()),
  );
  await expect(away).rejects.toBeInstanceOf(Unreached);
  const { pathname, hash } = own(SIGNED());
  const at = (origin: string, path = pathname) => elsewhere({ origin, pathname: path, hash });
  expect(at('https://mesaai.dev')).toEqual({
    itself: true,
    url: `https://mesa-hq.pages.dev/b${hash}`,
  });
  // Never back by itself, which would go round.
  expect(at('https://mesa-hq.pages.dev')).toEqual({
    itself: false,
    url: `https://mesaai.dev/b${hash}`,
  });
  expect(at('http://localhost:8788')).toBeUndefined();
  expect(at('https://mesaai.dev', `/s/${ID}`)).toBeUndefined();
});

test("each copy of the site's addresses is link.rs's", () => {
  const read = (path: string) => readFileSync(join(SITE, '..', path), 'utf8');
  const rust = read('rust/mesa-core/src/sessions/share/link.rs');
  const now = rust.match(/const SITE: &str = "([^"]+)";/)?.[1] ?? '';
  const before = rust.match(/const SITES: \[&str; 2\] = \[SITE, "([^"]+)"\];/)?.[1] ?? '';
  expect([now, before]).toEqual(['https://mesaai.dev', 'https://mesa-hq.pages.dev']);
  const broker = read('apps/broker/src/site.ts');
  expect(broker).toContain(`SITE = '${now}';`);
  expect(broker).toContain(`VIEWER_ORIGINS = [SITE, '${before}'];`);
  const page = read('site/share/link.js');
  expect(page).toContain(`SITE = '${now}';\nconst BEFORE = '${before}';`);
  for (const site of [now, before]) expect(isShareLink(`${site}/s/${ID}${HASH}`)).toBe(true);
});

test('a hostile share is drawn as text: no element of its own, no image, no script link', async () => {
  const { markdown } = await load('markdown.js');
  const { changesView, patchFiles } = await load('changes.js');
  const evil = '<script>alert(1)</script><img src=x onerror=alert(1)>';
  const page = window.document.body as unknown as HTMLElement;
  const every = [
    evil,
    `# ${evil}`,
    `- ${evil}`,
    `> ${evil}`,
    `| a |\n|---|\n| ${evil} |`,
    `\`\`\`${evil}\n${evil}\n\`\`\``,
    '![x](https://evil.example/pixel.png) [run](javascript:alert(1)) [data](data:text/html,x)',
    '[https://mesaai.dev](https://evil.example/login)',
    '[https://git.example.com/a](https://git.example.co)',
  ];
  page.append(...markdown(every.join('\n\n')));
  const patch = `diff --git a/x b/x\n--- a/x\n+++ b/${evil}\n@@ -1 +1 @@\n+${evil}\n`;
  page.append(...changesView(patchFiles(patch)));
  expect(page.querySelectorAll('script, img, iframe, object, style')).toHaveLength(0);
  const names = [...page.querySelectorAll('*')].flatMap((e) => e.getAttributeNames());
  expect(names.filter((name) => /^(on|style|srcdoc)/.test(name))).toEqual([]);
  const links = [...page.querySelectorAll('a')].map((a) => a.href);
  expect(links.every((href) => href.startsWith('https://'))).toBe(true);
  // A link that shows another address says where it goes.
  expect(page.textContent).toContain('https://mesaai.dev (evil.example)');
  expect(page.textContent).toContain('https://git.example.com/a (git.example.co)');
  expect(page.textContent).toContain(evil);
});

test('a reply keeps its Markdown, and no line stalls the page', async () => {
  const { markdown } = await load('markdown.js');
  const page = window.document.body as unknown as HTMLElement;
  page.append(
    ...markdown('Use `a*b` and **care**.\n\n1. one\n2. two\n   more\n\n```ts\nlet a;\n```\nend'),
  );
  const tags = [...page.children].map((c) => c.tagName);
  expect(tags).toEqual(['P', 'OL', 'FIGURE', 'P']);
  expect(page.querySelector('pre')?.textContent).toBe('let a;');
  expect(page.querySelector('li:last-child')?.textContent).toBe('two\nmore');
  const started = performance.now();
  for (const slow of ['[', '`', '**', '![](', '|-', '> ', '#', '- '])
    markdown(slow.repeat(100_000 / slow.length));
  expect(performance.now() - started).toBeLessThan(2000);
});

test('the changes are the patch, and what was left out', async () => {
  const { filesOf } = await load('changes.js');
  const patch =
    'diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1 +1,2 @@\n x\n+--- y\n+z\n' +
    'diff --git a/old b/old\ndeleted file mode 100644\n--- a/old\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone';
  const files = [
    { path: 'notes.md', added: 9, removed: 0, leftOut: false },
    { path: '.env', added: 1, removed: 0, leftOut: true },
  ];
  const read = filesOf({ patch, files }).map((f: Record<string, unknown>) => [
    f.path,
    f.added,
    f.removed,
  ]);
  expect(read).toEqual([
    ['src/a.ts', 2, 0],
    ['old', 0, 1],
    ['.env', 1, 0],
  ]);
});

test('a turn is what the person said with all that follows it', async () => {
  const { turnsOf } = await load('conversation.js');
  const froms = ['agent', 'you', 'steps', 'agent', 'command', 'you'].map((from) => ({ from }));
  const sizes = turnsOf(froms).map((t: { prompt?: unknown; rest: unknown[] }) => [
    !!t.prompt,
    t.rest.length,
  ]);
  expect(sizes).toEqual([
    [false, 1],
    [true, 2],
    [true, 0],
    [true, 0],
  ]);
});

test('an invitation is read whole or not at all', async () => {
  const { invitationAt } = await load('invitation.js');
  const said = {
    v: 1,
    url: 'https://github.com/lantern-cove/library',
    start: 'a'.repeat(40),
    name: 'Lantern Cove é',
    from: 'cy',
  };
  const at = (body: unknown) =>
    `#${Buffer.from(typeof body === 'string' ? body : JSON.stringify(body)).toString('base64url')}`;
  expect(invitationAt(at(said))).toEqual({
    app: `mesa://library${at(said)}`,
    name: 'Lantern Cove é',
    from: 'cy',
    place: 'github.com/lantern-cove/library',
  });
  for (const url of ['git@bitbucket.org:lark/kit.git', 'ssh://git@bitbucket.org/lark/kit'])
    expect(invitationAt(at({ ...said, url }))).toMatchObject({ place: 'bitbucket.org/lark/kit' });
  const long = { ...said, name: `\u{202e}${'x\n'.repeat(99)}`, from: null };
  expect(invitationAt(at(long))).toMatchObject({ name: 'x '.repeat(30), from: '' });
  expect(invitationAt(at({ ...said, name: '\u{200b}' }))).toMatchObject({ name: '' });
  expect(invitationAt(at({ v: 2 }))).toEqual({ newer: true, app: `mesa://library${at({ v: 2 })}` });
  for (const none of ['', '#']) expect(invitationAt(none)).toBeUndefined();
  for (const bad of [
    at(said).slice(0, -9),
    `${at(said)}.`,
    `#${'A'.repeat(4097)}`,
    '#!!',
    at('null'),
    at('[]'),
    at({ ...said, v: '1' }),
    at({ ...said, start: 'main' }),
    at({ ...said, url: 'https://evil.example/a/b' }),
    at({ ...said, url: 'https://github.com.evil.example/a/b' }),
    at({ ...said, url: 'https://github.com/only-owner' }),
    at({ ...said, url: 'https://github.com/a/..' }),
    at({ ...said, url: 'https://github.com/a/.git' }),
    at({ ...said, url: 'https://github.com@evil.example/a/b' }),
    at({ ...said, url: 'javascript:alert(1)' }),
  ])
    expect(invitationAt(bad), bad).toEqual({ broken: true });
});

test("a share Mesa's store does not have may be at a company's own server", async () => {
  const { fetched } = await load('open.js');
  const none = () => Promise.resolve(Response.json({ error: 'unknown_share' }, { status: 404 }));
  // Only the person knows, so the page offers Mesa and does not open it by itself.
  await expect(fetched({ fetch: 'x' }, none)).rejects.toMatchObject({
    app: 'asked',
    detail: expect.stringContaining(
      "If this session was shared through a company's own server, open the link in Mesa: this page reads only Mesa's own store.",
    ),
  });
  await expect(fetched({ fetch: 'x', host: 'tides.example.com' }, none)).rejects.toMatchObject({
    app: false,
    detail: expect.not.stringContaining('company'),
  });
});

test('the privacy policy runs no script, the visit counter included', () => {
  const headers = readFileSync(join(SITE, '_headers'), 'utf8');
  const policy = headers.match(/^\/privacy\n {2}Content-Security-Policy: (.+)$/m)?.[1] ?? '';
  expect(policy).toContain("default-src 'none';");
  expect(policy).not.toContain('script-src');
  const page = readFileSync(join(SITE, 'privacy.html'), 'utf8');
  expect(page).not.toMatch(/<script|(?:src|href)="(?!\/|#|mailto:|https:\/\/mesaai\.dev\/)/);
});

test("the pages run and fetch only what is Mesa's, by header and by tag", () => {
  const headers = readFileSync(join(SITE, '_headers'), 'utf8');
  for (const [file, path] of [
    ['s.html', '/s/*'],
    ['s.html', '/s'],
    ['b.html', '/b'],
    ['join.html', '/join'],
  ] as const) {
    const page = readFileSync(join(SITE, file), 'utf8');
    const policy = page.match(/http-equiv="Content-Security-Policy" content="([^"]+)"/)?.[1] ?? '';
    expect(headers).toContain(
      `${path}\n  Content-Security-Policy: ${policy}; frame-ancestors 'none'\n`,
    );
    expect(policy).toContain("default-src 'none'; script-src 'self';");
    expect(policy).not.toMatch(/unsafe|\*|data:/);
    expect(page.match(/(?:src|href)="(?!\/)[^"]*"/g)).toBeNull();
  }
  // The page's store is the app's.
  const fetching = readFileSync(join(SITE, '../rust/mesa-core/src/sources/fetch.rs'), 'utf8');
  const STORE = fetching.match(/const BROKER: &str = "([^"]+)";/)?.[1];
  expect(STORE).toBe('https://broker.mesaai.dev');
  expect(readFileSync(join(SITE, 's.html'), 'utf8')).toContain(`connect-src ${STORE};`);
  expect(readFileSync(join(SITE, 'share/link.js'), 'utf8')).toContain(`STORE = '${STORE}'`);
  for (const file of readdirSync(join(SITE, 'share')).filter((f) => f.endsWith('.js')))
    expect(readFileSync(join(SITE, 'share', file), 'utf8')).not.toMatch(
      /innerHTML|insertAdjacentHTML|document\.write|eval\(/,
    );
});

test('a share keeps crew conversations separate and checks their parent links', async () => {
  const { bundle } = await load('open.js');
  const report = { kind: 'done', message: 'Repaired', details: '/private/notes' };
  const child = { ...BUNDLE, parent: 0, title: 'Check the rope', report, crew: [BUNDLE] };
  const read = (parent: number) =>
    bundle(JSON.stringify({ ...BUNDLE, crew: [child, { ...child, parent }] }));
  const opened = read(1);
  expect(opened.title).toBe('Mend the net');
  expect(opened.crew[1].parent).toBe(1);
  expect(opened.crew[0].report).toEqual({ kind: 'done', message: 'Repaired' });
  expect(opened.crew[0]).not.toHaveProperty('crew');
  expect(() => read(2)).toThrow('cannot be read');
});
