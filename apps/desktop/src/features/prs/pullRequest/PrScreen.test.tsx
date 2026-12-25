// @vitest-environment happy-dom
import type { DiffRow, PrDetail, PrList, PrSince, TreeRow } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  button,
  click,
  diffMeta,
  envelope,
  failure,
  fakeBridge,
  fill,
  goToSessions,
  managedRow,
  prRow,
  renderWithMesa,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { PrScreen } from './PrScreen';

// Invented PRs and people: Lee's storefront PR on GitHub, Kofi's atlas-api PR on Bitbucket.

const hoursAgo = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();

const detail = (over: Partial<PrDetail> = {}): PrDetail => ({
  project: 'storefront',
  provider: 'github',
  number: 477,
  title: 'Cache menu images at the edge',
  url: 'https://example.test/storefront/pull/477',
  branch: 'feat/edge-image-cache',
  base: 'main',
  headRef: 'pull/477/head',
  updatedAt: hoursAgo(3),
  author: 'lee-park',
  bucket: 'updated',
  state: 'open',
  reviewed: null,
  since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
  additions: 233,
  deletions: 61,
  checks: 'passing',
  checkList: [],
  autoMerge: null,
  draft: false,
  conflict: false,
  body: '',
  threads: [
    {
      id: 'T1',
      author: 'ana-r',
      mine: true,
      answered: true,
      path: 'src/edge/cache.ts',
      line: 42,
      from: null,
      side: 'new',
      outdated: false,
      comments: [
        { author: 'ana-r', at: hoursAgo(9), body: 'Cache key ignores the image width' },
        { author: 'lee-park', at: hoursAgo(2), body: 'Width is part of the key now.' },
      ],
      body: 'Cache key ignores the image width',
      resolved: true,
      lastReply: { author: 'lee-park', body: 'Width is part of the key now.' },
    },
    {
      id: 'T2',
      author: 'ana-r',
      mine: true,
      answered: false,
      path: 'test/edge/cache.test.ts',
      line: null,
      from: null,
      side: 'new',
      outdated: true,
      comments: [{ author: 'ana-r', at: hoursAgo(9), body: 'Missing test for the 304 path' }],
      body: 'Missing test for the 304 path',
      resolved: false,
    },
    {
      id: 'T3',
      author: 'kim-o',
      mine: false,
      answered: false,
      path: 'src/edge/cache.ts',
      line: 40,
      from: null,
      side: 'old',
      outdated: false,
      comments: [{ author: 'kim-o', at: hoursAgo(8), body: 'Someone else asks about the TTL' }],
      body: 'Someone else asks about the TTL',
      resolved: false,
    },
  ],
  conversation: [],
  drafts: [],
  heldBack: [],
  files: [
    { path: 'src/edge/cache.ts', additions: 141, deletions: 38 },
    { path: 'test/edge/cache.test.ts', additions: 83, deletions: 19 },
  ],
  ...over,
});
const DRAFTS: PrDetail['drafts'] = [
  {
    id: 'D1',
    path: 'src/edge/cache.ts',
    line: 42,
    from: null,
    side: 'new',
    body: 'Key on the item id instead?',
  },
  {
    id: 'D2',
    path: null,
    line: null,
    from: null,
    side: null,
    body: 'Two correctness issues; the rest are nits.',
  },
];

/** Two files: in one a line changed on both sides and another did, and the other is new. */
const ROWS: DiffRow[] = [
  diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
  diffMeta('@@ -40,3 +40,3 @@'),
  { kind: 'change', left: 'const ttl = 30;', right: 'const ttl = 60;', oldLine: 40, newLine: 40 },
  { kind: 'context', left: 'let hits = 0;', right: 'let hits = 0;', oldLine: 41, newLine: 41 },
  { kind: 'change', left: 'key(item)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
  diffMeta('diff --git a/test/edge/cache.test.ts b/test/edge/cache.test.ts'),
  diffMeta('new file mode 100644'),
  diffMeta('@@ -0,0 +1 @@'),
  { kind: 'change', left: '', right: "test('304 keeps the body')", newLine: 1 },
];

const status = () => document.querySelector('[data-testid="pr-status"]')?.textContent ?? '';
const tab = (name: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((t) =>
    t.textContent?.startsWith(name),
  );
const labelled = (label: string) =>
  document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`) ?? undefined;
const side = () => document.querySelector('[role="tabpanel"]')?.textContent ?? '';
const section = (path: string) =>
  document.querySelector<HTMLElement>(`section[aria-label="${path}"]`);
/** The threads drawn in the diff, each with whether it is open and the one last gone to. */
const cards = () =>
  [...document.querySelectorAll<HTMLElement>('article')].map((card) => [
    card.getAttribute('aria-label'),
    card.querySelector('[aria-expanded]')?.getAttribute('aria-expanded') === 'true',
    card.hasAttribute('aria-current'),
  ]);
const files = () =>
  [...document.querySelectorAll<HTMLElement>('[aria-label="Changed files"] button')].map(
    (row) => row.textContent,
  );
const search = () => document.querySelector<HTMLInputElement>('input[aria-label="Search files"]');
const press = (key: string, on: EventTarget = document.body) =>
  act(async () => {
    on.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
    // A frame, for what waits for the column to be there.
    await new Promise((done) => setTimeout(done, 30));
  });

beforeEach(() => localStorage.clear());

/** The screen on `pr` and its diff, over `more` faked commands. */
async function show(
  pr: PrDetail,
  more: Parameters<typeof fakeBridge>[0] = {},
  props: Partial<Parameters<typeof PrScreen>[0]> = {},
) {
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(pr),
    'prs diff': () => envelope({ rows: ROWS }),
    ...more,
  });
  const byTestId = await renderWithMesa(
    <PrScreen project={pr.project} number={pr.number} onBack={() => undefined} {...props} />,
    bridge,
  );
  return { byTestId, calls };
}

test('each thread is under its line of its side, the resolved and outdated ones folded', async () => {
  await show(detail());
  expect(cards()).toEqual([
    ['Comment by kim-o, cache.ts:40 (old)', true, false],
    ['Comment by You, cache.ts:42', false, false],
    // On no line any more: above the file's own, with its place.
    ['Comment by You, cache.test.ts', false, false],
  ]);
  const text = section('src/edge/cache.ts')?.textContent ?? '';
  const order = [
    'const ttl = 30;',
    'Someone else asks',
    'let hits',
    'key(item, width)',
    'Cache key',
  ];
  expect(
    order.map((words) => text.indexOf(words)).every((at, i, all) => at > (all[i - 1] ?? 0)),
  ).toBe(true);
  expect(section('test/edge/cache.test.ts')?.textContent).toContain('Outdated');
});

test('N and P step through every thread, opening it, and typing N in the search moves nothing', async () => {
  await show(detail());
  const at = () => cards().findIndex(([, , selected]) => selected);
  await press('n');
  expect(at()).toBe(0);
  await press('n');
  expect(at()).toBe(1);
  expect(cards()[1]?.[1]).toBe(true);
  expect(document.body.textContent).toContain('2 of 3 comments');
  await press('p');
  await press('p');
  expect(at()).toBe(2);
  await press('n', search() ?? undefined);
  expect(at()).toBe(2);
});

test('the column lists every comment, and pressing one opens it on its line', async () => {
  await show(
    detail({
      conversation: [{ author: 'kim-o', at: hoursAgo(8), body: 'Nice work on the edge rules' }],
    }),
  );
  expect(tab('Comments')?.textContent).toBe('Comments 4');
  for (const words of [
    'cache.ts:40 (old)',
    'cache.test.tsOutdated',
    'Missing test for the 304 path',
    'Nice work on the edge rules',
  ])
    expect(side()).toContain(words);
  expect(side()).not.toContain('Cache key ignores');
  await click(document.querySelector<HTMLElement>('[data-group="Resolved"] button') ?? undefined);
  expect(side()).toContain('1 reply, new since you wrote');
  await click(
    document.querySelector<HTMLElement>('[data-group="Resolved"] li button') ?? undefined,
  );
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);
});

test('a thread on a file the diff does not have opens in the column', async () => {
  const [first] = detail().threads;
  if (!first) throw new Error('no thread');
  await show(detail({ threads: [{ ...first, path: 'docs/edge.md', resolved: false }] }));
  expect(cards()).toEqual([]);
  await press('n');
  expect(document.querySelector('[role="tabpanel"] article')?.textContent).toContain(
    'Width is part of the key now.',
  );
});

test('the files are a tree with counts, a closed folder says what is inside, and T searches', async () => {
  await show(detail());
  expect(files()).toEqual(['src/edge', 'cache.ts2+2 -2M', 'test/edge', 'cache.test.ts1+1 -0A']);
  const folder = () =>
    [...document.querySelectorAll<HTMLElement>('[aria-label="Changed files"] button')].find((row) =>
      row.textContent?.startsWith('test/edge'),
    );
  await click(folder());
  expect(folder()?.textContent).toBe('test/edge11 file');
  await press('t');
  expect(document.activeElement).toBe(search());
  await fill(search(), 'test');
  // What it found shows, though its folder was closed.
  expect(files()).toEqual(['test/edge', 'cache.test.ts1+1 -0A']);
  await press('Escape', search() ?? undefined);
  expect(search()?.value).toBe('');
  expect(files()).toHaveLength(3);
});

test('the columns hide and come back, and stay as left', async () => {
  await show(detail());
  await click(labelled('Hide files'));
  await click(labelled('Hide comments and details'));
  expect(search()).toBeNull();
  expect(document.querySelector('[role="tabpanel"]')).toBeNull();

  document.body.innerHTML = '';
  await show(detail());
  expect(search()).toBeNull();
  await click(labelled('Show files'));
  await click(labelled('Show comments and details'));
  expect(search()).not.toBeNull();
  expect(side()).toContain('Open');
});

test('a file opens whole and read only, and one that cannot says why', async () => {
  const { calls } = await show(detail(), {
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
  await show(detail(), {
    'prs diff': () => (fails ? failure('gh timed out', 'unavailable') : envelope({ rows: ROWS })),
  });
  expect(document.body.textContent).toContain('Could not read the changes: gh timed out');
  expect(document.querySelector('[aria-label="Changed files"]')?.textContent).toContain(
    'src/edge/cache.ts+141 -38',
  );
  fails = false;
  await click(button('Try again'));
  expect(section('src/edge/cache.ts')).not.toBeNull();
});

test('About has the description, where it stands, the checks, the bar and the voice', async () => {
  await show(
    detail({
      body: 'Images were read from the origin each time.',
      checkList: [{ name: 'unit tests', state: 'failing' }],
      checks: 'failing',
    }),
    { 'prs voice': () => envelope({ path: '/x/voice.md', text: 'Short, and kind.' }) },
  );
  expect(document.body.textContent).toContain('1 check failing');
  await click(tab('About'));
  for (const words of [
    'Images were read from the origin each time.',
    'feat/edge-image-cache',
    '1 of your 2 comments resolved',
    'unit tests',
    'a score of 7 out of 10',
    'Short, and kind.',
  ])
    expect(side()).toContain(words);
});

test('the lines under the head say what is new, a draft, a conflict, and how it ended', async () => {
  await show(detail());
  expect(status()).toBe(
    'lee-park pushed 3 commits and replied 2 times since your review 5h ago. 1 of your 2 comments resolved.Read the answers',
  );
  await click(button('Read the answers'));
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);

  await show(detail({ bucket: 'need' }));
  expect(status()).toBe('');
  await show(detail({ bucket: 'need', draft: true, conflict: true }));
  expect(status()).toContain('It conflicts with main, so it cannot be merged yet.');
  expect(status()).toContain('lee-park still has it as a draft.');
  await show(detail({ bucket: 'done', state: 'merged', conflict: true }));
  expect(status()).toBe('It is merged.');
  await show(detail({ bucket: 'done', state: 'closed' }));
  expect(status()).toBe('It was closed without a merge.');
});

test('an answer that a later read brings is landed on, over the diff of the new head', async () => {
  // The copy kept from an earlier visit, then what the provider says now.
  const old = detail({ headSha: 'a' });
  old.threads = old.threads.map((thread) => ({ ...thread, answered: false }));
  let pr = old;
  const { calls } = await show(old, { 'prs show': () => envelope(pr) }, { at: 'answers' });
  expect(cards().some(([, , current]) => current)).toBe(false);
  const diffs = () => calls.filter((c) => c[2] === 'diff').length;
  const before = diffs();
  pr = detail({ headSha: 'b' });
  await click(button('Resolve'));
  await press('Shift');
  expect(cards().filter(([, , current]) => current)).toEqual([
    ['Comment by You, cache.ts:42', true, true],
  ]);
  expect(diffs()).toBe(before + 1);
});

test('a thread that could not be opened again stays as it was', async () => {
  await show(
    detail(),
    { 'prs resolve': () => failure('gh timed out', 'unavailable') },
    { at: 'answers' },
  );
  await press('Shift');
  await click(button('Reopen'));
  expect(cards()).toContainEqual(['Comment by You, cache.ts:42', true, true]);
});

test('opened for the answers, it lands on the first new one', async () => {
  await show(detail(), {}, { at: 'answers' });
  await press('Shift');
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);
});

test('my drafts wait on the provider, with its submit link', async () => {
  await show(detail({ drafts: DRAFTS }));
  expect(status()).toContain(
    '2 draft comments are waiting on GitHub. Only you can see them until you submit.',
  );
  const submit = [...document.querySelectorAll<HTMLAnchorElement>('[data-testid="pr-status"] a')];
  expect(submit.map((a) => [a.textContent, a.getAttribute('href')])).toEqual([
    ['Submit on GitHub', 'https://example.test/storefront/pull/477'],
  ]);
  expect(side()).toContain('Key on the item id instead?');
  expect(side()).toContain('Review summary');
  await show(detail({ provider: 'bitbucket', drafts: DRAFTS.slice(0, 1) }));
  expect(status()).toContain('1 draft comment is waiting on Bitbucket. Only you can see it');
  expect(status()).toContain('Finish review in Bitbucket');
});

test('Resolve and Reopen ask core and read the PR again; a Bitbucket PR has neither', async () => {
  const { calls } = await show(detail(), {
    'prs resolve': (args) =>
      envelope({ thread: args.at(-1), resolved: !args.includes('--reopen'), receipt: null }),
  });
  await click(button('Resolve'));
  expect(calls.find((c) => c[2] === 'resolve')?.slice(-4)).toEqual([
    '--',
    'storefront',
    '477',
    'T3',
  ]);
  await click(button('Reopen'));
  expect(calls.filter((c) => c[2] === 'resolve').at(-1)).toContain('--reopen');
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(3);

  document.body.innerHTML = '';
  await show(detail({ provider: 'bitbucket' }));
  expect(button('Resolve')).toBeUndefined();
});

test('Discard asks first, then deletes the draft by its id and reads the PR again', async () => {
  let drafts = DRAFTS;
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail({ drafts })),
    'prs discard': (args) => {
      drafts = drafts.filter((d) => d.id !== args.at(-1));
      return envelope({ id: args.at(-1), receipt: null });
    },
  });
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} />,
    bridge,
  );
  const confirm = () =>
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-discard-draft"]') ?? undefined;

  // Cancel leaves the draft alone.
  await click(button('Discard'));
  expect(byTestId('discard-draft-dialog')[0]?.textContent).toContain(
    'It is deleted on GitHub and cannot be restored.',
  );
  await click(button('Cancel'));
  expect(calls.some((c) => c[2] === 'discard')).toBe(false);

  await click(button('Discard'));
  await click(confirm());
  expect(calls.find((c) => c[2] === 'discard')?.slice(-3)).toEqual(['storefront', '477', 'D1']);
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(2);
  expect(side()).not.toContain('Key on the item id');
});

test('Merge confirms with the checks state, then squash-merges through the app caller', async () => {
  let state: PrDetail['state'] = 'open';
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail({ state })),
    'prs merge': () => {
      state = 'merged';
      return envelope({ project: 'storefront', number: 477, method: 'squash', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} />,
    bridge,
  );
  const merges = () => calls.filter((c) => c[2] === 'merge').map((c) => c.slice(3));
  await click(button('Squash and merge'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('Its checks pass.');
  await click(button('Cancel'));
  expect(merges()).toEqual([]);

  await click(button('Squash and merge'));
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-merge-pr"]') ?? undefined,
  );
  expect(merges()).toEqual([['--caller', 'app', '--squash', '--', 'storefront', '477']]);
  // Read again, the merged PR offers no Merge.
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(2);
  expect(byTestId('merge-pr')).toHaveLength(0);
});

test('with failing checks the confirm is Merge anyway, which passes --yes', async () => {
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail({ checks: 'failing' })),
    'prs merge': () => envelope({ receipt: null }),
  });
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} />,
    bridge,
  );
  await click(button('Squash and merge'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('Its checks are failing.');
  await click(button('Merge anyway'));
  expect(calls.find((c) => c[2] === 'merge')).toContain('--yes');
});

test('Merge when checks pass turns on auto-merge, then the PR offers Cancel auto-merge', async () => {
  let autoMerge: PrDetail['autoMerge'] = null;
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail({ checks: 'pending', autoMerge })),
    'prs merge': (args) => {
      autoMerge = args.includes('--auto') ? 'rebase' : null;
      return envelope({ receipt: null });
    },
  });
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} />,
    bridge,
  );
  const merges = () => calls.filter((c) => c[2] === 'merge').map((c) => c.slice(3));
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="merge-method"]') ?? undefined,
  );
  await click(
    document.querySelector<HTMLElement>('[data-testid="merge-method-rebase"]') ?? undefined,
  );
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="merge-method"]') ?? undefined,
  );
  await click(document.querySelector<HTMLElement>('[data-testid="merge-when-ready"]') ?? undefined);
  await click(button('Merge when checks pass'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain(
    'GitHub merges it (Rebase and merge) once its required checks and reviews pass.',
  );
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-merge-pr"]') ?? undefined,
  );
  expect(merges()).toEqual([['--caller', 'app', '--auto', '--rebase', '--', 'storefront', '477']]);
  // Read again, auto-merge is on: no Merge, but the method and Cancel auto-merge.
  expect(byTestId('merge-pr')).toHaveLength(0);
  expect(byTestId('auto-merge-on')[0]?.textContent).toContain('Rebase and merge');
  await click(button('Cancel auto-merge'));
  expect(merges()[1]).toEqual(['--caller', 'app', '--disable-auto', '--', 'storefront', '477']);
  expect(byTestId('auto-merge-on')).toHaveLength(0);
  expect(byTestId('merge-pr')).toHaveLength(1);
});

test('only an open GitHub PR offers Merge', async () => {
  const byTestId = await renderWithMesa(
    <PrScreen project="storefront" number={477} onBack={() => undefined} />,
    fakeBridge({ 'prs show': () => envelope(detail({ provider: 'bitbucket' })) }).bridge,
  );
  expect(byTestId('merge-pr')).toHaveLength(0);
  await show(detail({ state: 'closed' }));
  expect(button('Squash and merge')).toBeUndefined();
});

test('a PR row opens its screen, which goes back to the list and is there again after', async () => {
  const list: PrList = {
    prs: [
      prRow({
        number: 477,
        title: 'Cache menu images at the edge',
        bucket: 'updated',
        since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
      }),
    ],
    blocked: [],
    problems: [],
    quiet: [],
  };
  const { bridge } = fakeBridge({
    prs: () => envelope(list),
    'prs show': () => envelope(detail()),
    'prs diff': () => envelope({ rows: ROWS }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-reviews')[0]);
  await click(byTestId('pr-row')[0]);
  expect(byTestId('pr-screen')).toHaveLength(1);
  expect(document.body.textContent).toContain('feat/edge-image-cache -> main');

  await goToSessions();
  expect(byTestId('pr-screen')).toHaveLength(0);
  await click(byTestId('nav-reviews')[0]);
  expect(byTestId('pr-screen')).toHaveLength(1);
  await click(byTestId('back-to-reviews')[0]);
  expect(byTestId('pr-screen')).toHaveLength(0);
  expect(byTestId('pr-row')).toHaveLength(1);
});

/** The PR screen with the board's sessions and the project's agent; the views it opened. */
async function startable(
  pr: PrDetail,
  opts: {
    sessions?: TreeRow[];
    agent?: string | null;
    start?: () => unknown;
    usual?: 'drafts' | 'post';
  } = {},
) {
  const views: WorkspaceView[] = [];
  let review = opts.usual ?? 'drafts';
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(pr),
    'prs defaults': (args) => {
      if (args.includes('--review')) review = args.includes('post') ? 'post' : 'drafts';
      return envelope({ review, bar: 7 });
    },
    'prs start':
      opts.start ??
      (() =>
        envelope({
          session: 'rev00001',
          round: 1,
          mode: 'drafts',
          worktree: '/wt/review/477',
          head: 'abc1234',
          existing: false,
        })),
  });
  const byTestId = await renderWithMesa(
    <NavigateContext value={(view) => views.push(view)}>
      <PrScreen
        project={pr.project}
        number={pr.number}
        sessions={opts.sessions ?? []}
        agent={'agent' in opts ? opts.agent : 'claude'}
        onBack={() => undefined}
      />
    </NavigateContext>,
    bridge,
  );
  const asked = (command: string) =>
    calls.filter((c) => c[1] === 'prs' && c[2] === command).map((c) => c.slice(1).join(' '));
  const started = () => asked('start');
  const saved = () => asked('defaults').filter((c) => c.includes('--review'));
  const shows = () => calls.filter((c) => c[1] === 'prs' && c[2] === 'show').length;
  return { byTestId, views, started, saved, shows };
}

test('Start review leaves drafts until the project posts, then opens the new session on its own, once', async () => {
  const { byTestId, views, started, shows } = await startable(detail({ bucket: 'need' }));
  expect(byTestId('start-review')[0]?.textContent).toBe('Start review');
  await click(byTestId('start-review')[0]);
  expect(started()).toEqual(['prs start --drafts -- storefront 477']);
  // The start reads the PR itself: the screen's own read is the only prs show.
  expect(shows()).toBe(1);
  expect(views).toEqual([{ kind: 'session', id: 'rev00001' }]);
});

test('the menu starts this one review the other way, and keeps nothing', async () => {
  const { byTestId, started, saved, views } = await startable(detail());
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(started()).toEqual(['prs start --post -- storefront 477']);
  expect(saved()).toEqual([]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00001' }]);
});

test('with the tick, the pick is kept as the usual one, and the button says it from then on', async () => {
  const { byTestId, started, saved } = await startable(detail(), {
    start: () => failure('cannot fetch pull request #477', 'internal'),
  });
  expect(byTestId('start-review')[0]?.textContent).toBe('Re-review');
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-always')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(saved()).toEqual(['prs defaults --review post -- storefront']);
  expect(byTestId('start-review')[0]?.textContent).toBe('Re-review and post');
  await click(byTestId('start-review')[0]);
  expect(started()).toEqual([
    'prs start --post -- storefront 477',
    'prs start --post -- storefront 477',
  ]);
});

test('posting is off, with why, when the project reviews with Codex', async () => {
  const { byTestId } = await startable(detail(), { agent: 'codex' });
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-post')[0]?.hasAttribute('data-disabled')).toBe(true);
  expect(document.body.textContent).toContain(
    'Posting needs Claude; storefront reviews with codex.',
  );
});

test('a live review session of the PR turns Start into Open review, and shows its round', async () => {
  const live = managedRow('rev00009', {
    project: 'storefront',
    review: { pr: 477, round: 2, mode: 'drafts', head: 'abc1234' },
  });
  const { byTestId, views, started } = await startable(detail(), { sessions: [live] });
  expect(byTestId('start-review')).toHaveLength(0);
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 2 · drafts, running');
  await click(byTestId('open-review')[0]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00009' }]);
  expect(started()).toEqual([]);
});

test('an idle review session the author has news since offers Re-review, which asks prs start', async () => {
  const idle = managedRow('rev00009', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
    lastState: { state: 'idle', confidence: 0.95, at: hoursAgo(1), source: 'hook' },
  });
  const { byTestId, started } = await startable(detail(), { sessions: [idle] });
  expect(byTestId('open-review')).toHaveLength(0);
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 1 · drafts');
  await click(byTestId('start-review')[0]);
  // Core opens it again on the same head, or stops it and starts round 2 on the new one.
  expect(started()).toEqual(['prs start --drafts -- storefront 477']);
});

test('a review already running elsewhere is opened, not started again; a failed start says why and can be tried again', async () => {
  const running = await startable(detail({ bucket: 'need' }), {
    start: () => envelope({ session: 'rev00007', existing: true, mode: 'drafts' }),
  });
  await click(running.byTestId('start-review')[0]);
  expect(running.views).toEqual([{ kind: 'session', id: 'rev00007' }]);

  document.body.innerHTML = '';
  const failed = await startable(detail({ bucket: 'need' }), {
    start: () => failure('cannot fetch pull request #477', 'internal'),
  });
  await click(failed.byTestId('start-review')[0]);
  expect(failed.views).toEqual([]);
  expect(document.body.textContent).toContain('cannot fetch pull request #477');
  expect(failed.byTestId('start-review')).toHaveLength(1);
});

test('posting waits for the project: disabled with Loading project until its agent is known', async () => {
  const { byTestId } = await startable(detail(), { agent: undefined });
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-post')[0]?.hasAttribute('data-disabled')).toBe(true);
  expect(document.body.textContent).toContain('Loading project');
});

test('a review already running the other way is opened, and the screen says how it leaves its comments', async () => {
  const { byTestId, views } = await startable(detail(), {
    start: () => envelope({ session: 'rev00007', existing: true, mode: 'drafts' }),
  });
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00007' }]);
  expect(document.body.textContent).toContain('so its comments are not posted');

  const posting = await startable(detail(), {
    start: () => envelope({ session: 'rev00008', existing: true, mode: 'post' }),
  });
  await click(posting.byTestId('start-review').at(-1));
  expect(document.body.textContent).toContain('so they are not left as drafts');
});

test('a PR that is not for me offers no Start review', async () => {
  const { byTestId } = await startable(detail({ bucket: 'other' }));
  expect(byTestId('start-review')).toHaveLength(0);
});

test("a re-review's verdicts label my threads and count; without them, resolved counts", async () => {
  const base = detail();
  const [t1, t2] = base.threads as [PrDetail['threads'][0], PrDetail['threads'][0]];
  await show(
    detail({
      threads: [
        { ...t1, verdict: { state: 'partly', round: 2 } },
        { ...t2, verdict: { state: 'not', round: 2 } },
      ],
    }),
  );
  expect(status()).toContain('1 of your 2 comments addressed or partly');
  const text = document.querySelector('[data-testid="pr-screen"]')?.textContent ?? '';
  expect(text).toContain('Partly addressed');
  expect(text).toContain('Not addressed');

  // A thread the re-review left unjudged counts by its resolved state.
  await show(detail({ threads: [t1, { ...t2, verdict: { state: 'partly', round: 2 } }] }));
  expect(status()).toContain('2 of your 2 comments addressed or partly');

  await show(detail());
  expect(status()).toContain('1 of your 2 comments resolved');
});

test('a review session run by Codex says only its prompt guards it', async () => {
  const codex = managedRow('rev00010', {
    project: 'storefront',
    agent: 'codex',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  const { byTestId } = await startable(detail(), { sessions: [codex], agent: 'codex' });
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toContain('guarded by its prompt only');
  const claude = managedRow('rev00011', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  document.body.innerHTML = '';
  const again = await startable(detail(), { sessions: [claude] });
  await click(tab('About'));
  expect(again.byTestId('review-label').at(-1)?.textContent).not.toContain('prompt only');
});

/** What came after my review: one line, with a thread on it. */
const NEW_ROWS: DiffRow[] = [
  diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
  diffMeta('@@ -40,3 +40,3 @@'),
  { kind: 'context', left: 'const ttl = 60;', right: 'const ttl = 60;', oldLine: 40, newLine: 40 },
  { kind: 'context', left: 'let hits = 0;', right: 'let hits = 0;', oldLine: 41, newLine: 41 },
  { kind: 'change', left: 'key(it)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
];
/** The screen on a next round, whose changes since my review are `since`; which changes it asked for. */
async function nextRound(since: Partial<PrSince> = {}, over: Partial<PrDetail> = {}) {
  const said = { commit: 'a1', gone: false, commits: 2, ...since };
  const { calls } = await show(detail({ reviewed: { commit: 'a1', moved: true }, ...over }), {
    'prs diff': (args) =>
      args.includes('--since-review')
        ? envelope({ rows: said.commits === null ? ROWS : NEW_ROWS, since: said })
        : envelope({ rows: ROWS }),
  });
  return () => calls.filter((c) => c[2] === 'diff').map((c) => c.includes('--since-review'));
}
const which = () =>
  [...document.querySelectorAll('[aria-label="Which changes"] [role="radio"]')].map((option) => [
    option.textContent,
    option.getAttribute('aria-checked') === 'true',
  ]);

test('a next round opens on what came since my review, and has all the changes too', async () => {
  const asked = await nextRound();
  expect(asked()).toEqual([true]);
  expect(which()).toEqual([
    ['Since your review', true],
    ['All changes', false],
  ]);
  // Git's count, not the provider's three.
  const line =
    'lee-park pushed 2 commits and replied 2 times since your review 5h ago. 1 of your 2 comments resolved.Read the answers';
  expect(status()).toBe(line);
  expect(files()).toEqual(['src/edge', 'cache.ts1+1 -1M']);
  // The old line of another's comment is the base's, which is not on the left here.
  expect(cards()).toEqual([['Comment by You, cache.ts:42', false, false]]);
  await press('n');
  await press('n');
  expect(cards()).toEqual([['Comment by You, cache.ts:42', true, true]]);
  expect(document.body.textContent).toContain('1 of 1 comment');

  await click(button('All changes'));
  expect(asked()).toEqual([true, false]);
  expect(cards()).toHaveLength(3);
  expect(status()).toBe(line);
});

test('a comment the shorter diff does not have is in the column, and goes to it in all', async () => {
  await nextRound();
  expect(side()).toContain('Missing test for the 304 path');
  const row = [...document.querySelectorAll<HTMLElement>('[role="tabpanel"] li button')].find((b) =>
    b.textContent?.includes('Someone else asks'),
  );
  await click(row);
  await press('Shift');
  expect(which()[1]).toEqual(['All changes', true]);
  expect(cards()[0]).toEqual(['Comment by kim-o, cache.ts:40 (old)', true, true]);
});

test('a comment pressed while the changes are read waits for them, and stays on the shorter diff', async () => {
  let answer = () => {};
  const read = new Promise<void>((resolve) => {
    answer = resolve;
  });
  const since = { commit: 'a1', gone: false, commits: 2 };
  await show(detail({ reviewed: { commit: 'a1', moved: true } }), {
    'prs diff': () => read.then(() => envelope({ rows: NEW_ROWS, since })),
  });
  await click(document.querySelector<HTMLElement>('[data-group="Resolved"] button') ?? undefined);
  const mine = [...document.querySelectorAll<HTMLElement>('[role="tabpanel"] li button')].find(
    (row) => row.textContent?.includes('cache.ts:42'),
  );
  expect(mine).toBeDefined();
  await click(mine);
  expect(cards()).toEqual([]);
  answer();
  await press('Shift');
  await press('Shift');
  expect(which()[0]).toEqual(['Since your review', true]);
  expect(cards()).toEqual([['Comment by You, cache.ts:42', true, true]]);
});

test('when what is new cannot be told, all the changes show, with why', async () => {
  await nextRound({ gone: true, commits: null }, { bucket: 'waiting' });
  expect(which()).toEqual([]);
  expect(cards()).toHaveLength(3);
  expect(status()).toContain('The commit you reviewed is gone, so these are all the changes.');
  await nextRound({ commits: null, problem: 'cannot fetch main: timed out' });
  expect(status()).toContain('as Mesa could not compare: cannot fetch main: timed out.');
});
