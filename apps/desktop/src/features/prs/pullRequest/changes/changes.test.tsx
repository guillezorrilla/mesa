// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fill,
  labelled,
  PR_ROWS,
  prDetail,
  tab,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { files, pressKey, search, section, showPr, side } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

test('the files are a tree with counts, a closed folder says what is inside, and T searches', async () => {
  await showPr(prDetail);
  expect(files()).toEqual(['src/edge', 'cache.ts2+2 -2M', 'test/edge', 'cache.test.ts1+1 -0A']);
  const folder = () =>
    [...document.querySelectorAll<HTMLElement>('[aria-label="Changed files"] button')].find((row) =>
      row.textContent?.startsWith('test/edge'),
    );
  await click(folder());
  expect(folder()?.textContent).toBe('test/edge11 file');
  await pressKey('t');
  expect(document.activeElement).toBe(search());
  await fill(search(), 'test');
  // What it found shows, though its folder was closed.
  expect(files()).toEqual(['test/edge', 'cache.test.ts1+1 -0A']);
  await pressKey('Escape', search() ?? undefined);
  expect(search()?.value).toBe('');
  expect(files()).toHaveLength(3);
});

test('a file whose lines are not counted shows without counts, with or without its diff', async () => {
  const line = (text: string) => ({ kind: 'meta' as const, left: text, right: text });
  const lock = { path: 'yarn.lock', additions: null, deletions: null };
  const pr = () => prDetail({ provider: 'bitbucket', additions: 9, deletions: 1, files: [lock] });
  const head = () => document.querySelector('header')?.textContent;
  // Bitbucket's own words in place of the lines.
  const words = 'File excluded by pattern "yarn.lock"';
  await showPr(pr, {
    'prs diff': () => envelope({ rows: [line('diff --git a/yarn.lock b/yarn.lock'), line(words)] }),
  });
  expect(files()).toEqual(['yarn.lockM']);
  expect(section('yarn.lock')?.textContent).toContain('yarn.lock');
  expect(head()).toContain('+9 -1');

  document.body.innerHTML = '';
  await showPr(() => ({ ...pr(), additions: null, deletions: null }), {
    'prs diff': () => failure('twg timeout', 'internal'),
  });
  expect(document.querySelector('[aria-label="Changed files"]')?.textContent).toBe('yarn.lock');
  expect(head()).not.toContain('+0');
});

test('the columns hide and come back, and stay as left', async () => {
  await showPr(prDetail);
  await click(labelled('Hide files'));
  await click(labelled('Hide comments and details'));
  expect(search()).toBeNull();
  expect(document.querySelector('[role="tabpanel"]')).toBeNull();

  document.body.innerHTML = '';
  await showPr(prDetail);
  expect(search()).toBeNull();
  await click(labelled('Show files'));
  await click(labelled('Show comments, checks and details'));
  expect(search()).not.toBeNull();
  expect(side()).toContain('Open');
});

test('a file opens whole and read only, and one that cannot says why', async () => {
  const { calls } = await showPr(prDetail, {
    'prs file': (args) =>
      args.some((arg) => arg.includes('test.ts'))
        ? failure('`test/edge/cache.test.ts` is not text', 'usage')
        : envelope({ path: 'src/edge/cache.ts', text: 'const ttl = 60;\nlet hits = 0;\n' }),
  });
  const open = (path: string) =>
    click(section(path)?.querySelector<HTMLElement>('[aria-label="Open file"]') ?? undefined);
  await open('src/edge/cache.ts');
  expect(calls.find((c) => c[2] === 'file')?.slice(3)).toEqual([
    '--path=src/edge/cache.ts',
    '--',
    'storefront',
    '477',
  ]);
  const { editor, text } = await shownEditor();
  expect(text()).toContain('let hits = 0;');
  expect(editor.getRawOptions().readOnly).toBe(true);
  await click(tab('Changes'));
  expect(document.querySelector('[data-testid="whole-file"]')).toBeNull();

  await open('test/edge/cache.test.ts');
  expect(document.querySelector('[data-testid="whole-file"]')?.textContent).toContain(
    'is not text',
  );
  // The tree marks it, and a file pressed there is shown in the changes.
  const marked = () => document.querySelector('[aria-label="Changed files"] [aria-current]');
  expect(marked()?.getAttribute('title')).toContain('test/edge/cache.test.ts');
  // Said in its place alone, not as an alert too.
  expect(document.body.textContent?.split('is not text')).toHaveLength(2);
  await click(document.querySelector<HTMLElement>('[title$=": src/edge/cache.ts"]') ?? undefined);
  expect(document.querySelector('[data-testid="whole-file"]')).toBeNull();
  expect(marked()?.getAttribute('title')).toContain('src/edge/cache.ts');
});

test('changes that cannot be read say so with the files as counted, and are read again', async () => {
  let fails = true;
  await showPr(prDetail, {
    'prs diff': () =>
      fails ? failure('gh timed out', 'unavailable') : envelope({ rows: PR_ROWS }),
  });
  expect(document.body.textContent).toContain('Could not read the changes: gh timed out');
  expect(document.querySelector('[aria-label="Changed files"]')?.textContent).toContain(
    'src/edge/cache.ts+141 -38',
  );
  fails = false;
  await click(button('Try again'));
  expect(section('src/edge/cache.ts')).not.toBeNull();
});
