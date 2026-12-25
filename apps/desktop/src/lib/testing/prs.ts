import type { DiffRow, PrDetail } from '@mesa/core';
import { diffMeta } from './fixtures';

// Invented PRs and people: Lee's storefront PR on GitHub.

export const hoursAgo = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();

/** Lee's storefront pull request, with three threads on its two files. */
export const prDetail = (over: Partial<PrDetail> = {}): PrDetail => ({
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
  mine: false,
  reviewed: null,
  since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
  additions: 233,
  deletions: 61,
  checks: 'passing',
  checkList: [],
  autoMerge: null,
  draft: false,
  conflict: false,
  headSha: 'b2c3d4e5f6a7',
  mayMerge: true,
  merge: {
    methods: ['squash', 'merge', 'rebase'],
    method: 'squash',
    elsewhere: null,
    auto: true,
    blocked: [],
  },
  verdict: null,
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
        { author: 'ana-r', mine: true, at: hoursAgo(9), body: 'Cache key ignores the image width' },
        {
          author: 'lee-park',
          mine: false,
          new: true,
          at: hoursAgo(2),
          body: 'Width is part of the key now.',
        },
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
      comments: [
        { author: 'ana-r', mine: true, at: hoursAgo(9), body: 'Missing test for the 304 path' },
      ],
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
      comments: [
        { author: 'kim-o', mine: false, at: hoursAgo(8), body: 'Someone else asks about the TTL' },
      ],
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
export const PR_DRAFTS: PrDetail['drafts'] = [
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
export const PR_ROWS: DiffRow[] = [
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
