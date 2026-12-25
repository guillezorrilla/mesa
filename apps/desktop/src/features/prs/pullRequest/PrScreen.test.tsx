// @vitest-environment happy-dom
import type { PrDetail, PrList, TreeRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  button,
  click,
  diffMeta,
  envelope,
  failure,
  fakeBridge,
  goToSessions,
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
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
  since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
  additions: 233,
  deletions: 61,
  checks: 'passing',
  checkList: [],
  autoMerge: null,
  body: '',
  threads: [
    {
      id: 'T1',
      author: 'ana-r',
      mine: true,
      path: 'src/edge/cache.ts',
      line: 42,
      from: null,
      side: 'new',
      outdated: false,
      comments: [],
      body: 'Cache key ignores the image width',
      resolved: true,
      lastReply: { author: 'lee-park', body: 'Width is part of the key now.' },
    },
    {
      id: 'T2',
      author: 'ana-r',
      mine: true,
      path: 'test/edge/cache.test.ts',
      line: null,
      from: null,
      side: 'new',
      outdated: true,
      comments: [],
      body: 'Missing test for the 304 path',
      resolved: false,
    },
    {
      id: 'T3',
      author: 'kim-o',
      mine: false,
      path: 'src/edge/cache.ts',
      line: 50,
      from: 48,
      side: 'new',
      outdated: false,
      comments: [],
      body: 'Someone else asks about the TTL',
      resolved: false,
    },
  ],
  conversation: [],
  drafts: [],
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
    line: 91,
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

const status = () => document.querySelector('[data-testid="pr-status"]')?.textContent ?? '';
const tab = (name: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((t) =>
    t.textContent?.startsWith(name),
  );
const selectedTab = () =>
  document.querySelector('[role="tab"][aria-selected="true"]')?.textContent ?? '';

beforeEach(() => localStorage.clear());

async function show(pr: PrDetail) {
  const { bridge, calls } = fakeBridge({ 'prs show': () => envelope(pr) });
  await renderWithMesa(<PrScreen project={pr.project} number={pr.number} />, bridge);
  return calls;
}

test('the status says, per state, where the PR stands in one sentence', async () => {
  await show(detail());
  expect(status()).toContain(
    'lee-park pushed 3 commits and replied 2 times since your review 5h ago.',
  );
  expect(status()).toContain('1 of your 2 threads resolved');

  await show(
    detail({
      bucket: 'need',
      since: { lastWord: null, commits: 1, replies: 0, resolved: 0, threads: 0 },
    }),
  );
  expect(status()).toContain('lee-park asked for your review.');
  expect(status()).toContain('Updated 3h ago.');

  await show(detail({ bucket: 'waiting' }));
  expect(status()).toContain('Nothing new since your review 5h ago.');
  expect(status()).toContain('It moves to Updated as soon as lee-park pushes or replies.');
});

test('pending drafts come first, with the submit link on their provider', async () => {
  await show(detail({ drafts: DRAFTS }));
  expect(status()).toContain('2 draft comments are waiting on GitHub. Only you can see them.');
  expect(status()).toContain('Nothing is posted until you submit.');
  const submit = [...document.querySelectorAll<HTMLAnchorElement>('[data-testid="pr-status"] a')];
  expect(submit.map((a) => [a.textContent, a.getAttribute('href')])).toEqual([
    ['Submit on GitHub', 'https://example.test/storefront/pull/477'],
  ]);

  await show(detail({ provider: 'bitbucket', drafts: DRAFTS.slice(0, 1) }));
  expect(status()).toContain('1 draft comment is waiting on Bitbucket. Only you can see it.');
  expect(status()).toContain('Finish review in Bitbucket');
});

test("drafts never hide the author's news, and older ages stay relative", async () => {
  await show(
    detail({
      drafts: DRAFTS,
      since: { lastWord: hoursAgo(72), commits: 3, replies: 2, resolved: 1, threads: 2 },
    }),
  );
  expect(status()).toContain('2 draft comments are waiting on GitHub.');
  expect(status()).toContain(
    'lee-park pushed 3 commits and replied 2 times since your review 3d ago.',
  );
  expect(status()).toContain('1 of your 2 threads resolved');
  await show(detail({ bucket: 'need', updatedAt: hoursAgo(24 * 21) }));
  expect(status()).toContain('Updated 3w ago.');
});

test('the tabs open on drafts, else my comments, else files, and switch on click', async () => {
  await show(detail({ drafts: DRAFTS }));
  expect(selectedTab()).toBe('Drafts2');
  expect(document.querySelector('[data-testid="pr-tab-drafts"]')?.textContent).toContain(
    'Review summary',
  );

  await show(detail());
  expect(selectedTab()).toBe('Your comments2');
  const comments = document.querySelector('[data-testid="pr-tab-comments"]')?.textContent ?? '';
  expect(comments).toContain('src/edge/cache.ts:42');
  expect(comments).toContain('lee-park · latest replyWidth is part of the key now.');
  expect(comments).toContain('No reply yet');
  expect(comments).toContain('Resolved');
  expect(comments).toContain('Open');

  await click(tab('Files'));
  expect(selectedTab()).toBe('Files2');
  expect(document.querySelector('[data-testid="pr-tab-files"]')?.textContent).toContain(
    'test/edge/cache.test.ts+83 -19',
  );

  await show(detail({ threads: [] }));
  expect(selectedTab()).toBe('Files2');
});

test("the Files tab reads the PR's patch only when opened and shows each file's diff", async () => {
  const rows = [
    diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
    diffMeta('@@ -41,2 +41,2 @@'),
    {
      kind: 'context',
      left: 'const ttl = 60;',
      right: 'const ttl = 60;',
      oldLine: 41,
      newLine: 41,
    },
    { kind: 'change', left: 'key(item)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
    diffMeta('diff --git a/test/edge/cache.test.ts b/test/edge/cache.test.ts'),
    diffMeta('new file mode 100644'),
    diffMeta('@@ -0,0 +1 @@'),
    { kind: 'change', left: '', right: "test('304 keeps the body')", newLine: 1 },
  ];
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail()),
    'prs diff': () => envelope({ rows }),
  });
  await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
  const diffs = () => calls.filter((c) => c[1] === 'prs' && c[2] === 'diff');
  expect(diffs()).toEqual([]);

  await click(tab('Files'));
  expect(diffs().map((c) => c.slice(2))).toEqual([['diff', '--', 'storefront', '477']]);
  const files = document.querySelectorAll<HTMLButtonElement>(
    '[data-testid="pr-tab-files"] [aria-label="Changed files"] button',
  );
  expect([...files].map((f) => f.textContent)).toEqual([
    'src/edge',
    'cache.ts+1 -1M',
    'test/edge',
    'cache.test.ts+1 -0A',
  ]);
  const open = document.querySelector('section[aria-label="src/edge/cache.ts"]')?.textContent ?? '';
  expect(open).toContain('key(item)');
  expect(open).toContain('key(item, width)');

  await click(files[3]);
  expect(
    document.querySelector('section[aria-label="test/edge/cache.test.ts"]')?.textContent,
  ).toContain("test('304 keeps the body')");
});

test('Resolve and Reopen on my threads ask core and read the PR again; a Bitbucket PR has neither', async () => {
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(detail()),
    'prs resolve': (args) =>
      envelope({ thread: args.at(-1), resolved: !args.includes('--reopen'), receipt: null }),
  });
  await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
  await click(tab('Your comments'));
  await click(button('Resolve'));
  expect(calls.find((c) => c[2] === 'resolve')?.slice(-4)).toEqual([
    '--',
    'storefront',
    '477',
    'T2',
  ]);
  await click(button('Reopen'));
  expect(calls.filter((c) => c[2] === 'resolve').at(-1)).toContain('--reopen');
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(3);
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
  const byTestId = await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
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
  expect(selectedTab()).toBe('Drafts1');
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
  const byTestId = await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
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
  const byTestId = await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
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
  const byTestId = await renderWithMesa(<PrScreen project="storefront" number={477} />, bridge);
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
    <PrScreen project="storefront" number={477} />,
    fakeBridge({ 'prs show': () => envelope(detail({ provider: 'bitbucket' })) }).bridge,
  );
  expect(byTestId('merge-pr')).toHaveLength(0);
  await show(detail({ state: 'closed' }));
  expect(button('Squash and merge')).toBeUndefined();
});

test('a PR row in the sidebar opens its detail', async () => {
  const list: PrList = {
    prs: [
      {
        project: 'storefront',
        provider: 'github',
        number: 477,
        title: 'Cache menu images at the edge',
        url: 'https://example.test/storefront/pull/477',
        branch: 'feat/edge-image-cache',
        author: 'lee-park',
        updatedAt: '2026-10-13T11:40:00Z',
        bucket: 'updated',
        since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
      },
    ],
    blocked: [],
    problems: [],
    quiet: [],
  };
  const { bridge } = fakeBridge({
    prs: () => envelope(list),
    'prs show': () => envelope(detail()),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-reviews')[0]);
  await click(byTestId('pr-row')[0]);
  expect(byTestId('pr-screen')).toHaveLength(1);
  expect(document.body.textContent).toContain('feat/edge-image-cache -> main');

  // Picking Files, leaving for Sessions and coming back: the same PR, on Files.
  await click(tab('Files'));
  await goToSessions();
  expect(byTestId('pr-screen')).toHaveLength(0);
  await click(byTestId('nav-reviews')[0]);
  expect(byTestId('pr-screen')).toHaveLength(1);
  expect(
    document.querySelector('[aria-label="Pull request detail"] [aria-selected="true"]')
      ?.textContent,
  ).toMatch(/^Files/);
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
      return envelope({ review });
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
  expect(byTestId('start-progress')[0]?.textContent).toContain(
    'Read the PR and check out its head',
  );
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
  await click(button('Back'));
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
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 2 · drafts · running');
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
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 1 · drafts');
  await click(byTestId('start-review')[0]);
  // Core opens it again on the same head, or stops it and starts round 2 on the new one.
  expect(started()).toEqual(['prs start --drafts -- storefront 477']);
});

test('a review already running elsewhere is opened, not started again; a failed start stays, with Back', async () => {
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
  expect(failed.byTestId('start-progress')[0]?.textContent).toContain('Back');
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

test("a re-review's verdicts label my threads and fill the bar; without them, resolved counts", async () => {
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
  expect(status()).toContain('1 of your 2 threads addressed or partly');
  await click(tab('Your comments'));
  const text = document.querySelector('[data-testid="pr-screen"]')?.textContent ?? '';
  expect(text).toContain('Partly addressed');
  expect(text).toContain('Not addressed');

  // A thread the re-review left unjudged counts by its resolved state.
  await show(detail({ threads: [t1, { ...t2, verdict: { state: 'partly', round: 2 } }] }));
  expect(status()).toContain('2 of your 2 threads addressed or partly');

  await show(detail());
  expect(status()).toContain('1 of your 2 threads resolved');
});

test('a review session run by Codex says only its prompt guards it', async () => {
  const codex = managedRow('rev00010', {
    project: 'storefront',
    agent: 'codex',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  const { byTestId } = await startable(detail(), { sessions: [codex], agent: 'codex' });
  expect(byTestId('review-label')[0]?.textContent).toContain('guarded by its prompt only');
  const claude = managedRow('rev00011', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  const again = await startable(detail(), { sessions: [claude] });
  expect(again.byTestId('review-label').at(-1)?.textContent).not.toContain('prompt only');
});
