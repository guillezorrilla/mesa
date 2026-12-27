// @vitest-environment happy-dom
import type { DecisionStatus, ScopedContext } from '@mesa/core';
import { expect, test } from 'vitest';
import { click, envelope, failure, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { DecisionAssistancePanel } from './DecisionAssistancePanel';

const STATUS: DecisionStatus = {
  session: 'aaaaaaaa',
  project: 'lantern-cove',
  model: 'jev',
  off: false,
  sites: [
    {
      site: 'relevance',
      mode: 'automatic',
      acceptAt: 0.813,
      experimental: true,
      measured: { quality: { n: 30, accepted: 27, right: 27 } },
    },
    { site: 'next-step', mode: 'on-demand', acceptAt: 0.6, experimental: true },
    { site: 'evidence', mode: 'on-demand', acceptAt: 0.8 },
  ],
  deadlines: { automatic: 1500, 'on-demand': 10000 },
  packetChars: 4096,
  ready: 2,
  use: [
    {
      at: new Date().toISOString(),
      site: 'relevance',
      mode: 'on-demand',
      status: 'accepted',
      latencyMs: 0,
      cached: true,
    },
    {
      at: new Date().toISOString(),
      site: 'next-step',
      mode: 'on-demand',
      status: 'unavailable',
      latencyMs: 1500,
      reason: 'Jev did not answer within 1500 ms',
    },
  ],
};

const excerpt = 'Feed import retries go through the helper.';
const modified = '2026-10-01T00:00:00.000Z';
const CONTEXT = {
  session: 'aaaaaaaa',
  project: 'lantern-cove',
  query: 'Make the feed import retry',
  required: { goal: 'Make the feed import retry' },
  sources: [
    {
      id: 'note:projects/lantern-cove/retry.md',
      title: 'Retry',
      excerpt,
      line: 26,
      bodyLine: 22,
      modified,
      shared: ['feed', 'import'],
    },
  ],
  evaluation: { site: 'relevance', mode: 'on-demand', status: 'accepted', latencyMs: 80 },
  advice:
    'Most relevant: note:projects/lantern-cove/retry.md (margin 0.90, jev-1.16.0). Read it before relying on it.',
} satisfies ScopedContext;

const text = (byTestId: (id: string) => HTMLElement[], id: string) =>
  byTestId(id)[0]?.textContent ?? '';

test("the panel shows each site's mode, the deadlines and recent use, turns the session off, and previews its context", async () => {
  let status = STATUS;
  let context: ScopedContext = CONTEXT;
  let current = modified;
  const { bridge, calls } = fakeBridge({
    'decisions status': () => envelope(status),
    'decisions off': () => {
      status = {
        ...status,
        off: true,
        sites: status.sites.map((s) => ({ ...s, mode: 'off' as const })),
      };
      return envelope({ session: 'aaaaaaaa', off: true, changed: true });
    },
    'decisions context': () => envelope(context),
    'vault read': () =>
      envelope({
        preview: 'markdown',
        modified: current,
        body: `${'Intro\n'.repeat(21)}${excerpt}\nWait one minute.`,
      }),
  });
  const byTestId = await renderWithMesa(<DecisionAssistancePanel session="aaaaaaaa" />, bridge);
  const panel = text(byTestId, 'session-decisions');
  expect(calls).toContainEqual(['--json', 'decisions', 'status', '--session', 'aaaaaaaa']);
  expect(panel).toContain('Model jev');
  expect(panel).toContain(
    'relevanceAutomatic (experimental)Quality: 100% right where it answered, on 90% of 30 held-out cases. Paired workflows: not measured.',
  );
  expect(panel).toContain('next-stepOn demand (experimental)');
  expect(panel).toContain('evidenceOn demand');
  expect(panel).toContain('Deadlines 1.5 s per turn, 10 s on demand. 2 ready answers');
  expect(text(byTestId, 'session-decision-use')).toBe(
    'now relevance accepted, ready answernow next-step unavailable, 1500 ms: Jev did not answer within 1500 ms',
  );

  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Preview context'),
  );
  expect(calls).toContainEqual(['--json', 'decisions', 'context', '--session', 'aaaaaaaa']);
  const preview = byTestId('session-context-preview')[0];
  if (!preview) throw new Error('Missing preview');
  expect(preview.textContent).toContain('projects/lantern-cove/retry.md:26');
  expect(preview.textContent).toContain('Updated 2026-10-01 · Matches feed, import');
  expect(preview.textContent).toContain(excerpt);
  await click(preview.querySelector('button') ?? undefined);
  expect(calls).toContainEqual(['--json', 'vault', 'read', '--', 'projects/lantern-cove/retry.md']);
  expect(preview.querySelector('mark')?.textContent).toBe(excerpt);
  expect(preview.textContent).toContain('Wait one minute.');

  await click(preview.querySelector('button') ?? undefined);
  current = '2026-10-02T00:00:00.000Z';
  await click(preview.querySelector('button') ?? undefined);
  expect(text(byTestId, 'session-decisions')).toContain('The source changed');
  expect(text(byTestId, 'session-decisions')).not.toContain(excerpt);
  expect(byTestId('session-context-preview')).toHaveLength(0);

  context = {
    ...CONTEXT,
    sources: [{ id: 'note:older.md', title: 'Earlier note', excerpt: 'Legacy excerpt.' }],
  };
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Preview context'),
  );
  expect(text(byTestId, 'session-context-preview')).toContain('Legacy excerpt.');
  expect(byTestId('session-context-preview')[0]?.querySelector('button')).toBeNull();

  await click(
    document.querySelector<HTMLElement>('[aria-label="Decision assistance for this session"]') ??
      undefined,
  );
  expect(calls).toContainEqual(['--json', 'decisions', 'off', '--session', 'aaaaaaaa']);
  expect(text(byTestId, 'session-decisions')).toContain('relevanceOff');
  expect(
    [...document.querySelectorAll('button')].some((b) => b.textContent === 'Preview context'),
  ).toBe(false);
});

test('with no Decision model the switch still controls Impact lessons; a refused session shows why', async () => {
  const none = fakeBridge();
  const byTestId = await renderWithMesa(
    <DecisionAssistancePanel session="aaaaaaaa" />,
    none.bridge,
  );
  expect(text(byTestId, 'session-decisions')).toContain('Off: no Decision model');
  // Outside the app nothing opens Settings, so it offers no Set up (App.test.tsx clicks it).
  expect([...document.querySelectorAll('button')].some((b) => b.textContent === 'Set up')).toBe(
    false,
  );
  const toggle = document.querySelector('[aria-label="Decision assistance for this session"]');
  expect(toggle?.getAttribute('data-state')).toBe('checked');
  expect(toggle?.hasAttribute('disabled')).toBe(false);
  expect(text(byTestId, 'session-decisions')).toContain('Impact lessons are on');
  expect(none.calls.filter((argv) => argv[2] === 'context')).toEqual([]);

  document.body.innerHTML = '';
  const refused = fakeBridge({
    'decisions status': () =>
      failure('session aaaaaaaa ended at 2026-09-24T13:00:00.000Z', 'usage'),
  });
  await renderWithMesa(<DecisionAssistancePanel session="aaaaaaaa" />, refused.bridge);
  expect(document.body.textContent).toContain('session aaaaaaaa ended at 2026-09-24T13:00:00.000Z');
});

test('tests recall locally without feedback and leaves the goal unchanged', async () => {
  const { bridge, calls } = fakeBridge({
    'vault read': () =>
      envelope({ preview: 'markdown', modified: 'changed', body: 'A replacement' }),
    'decisions context': () =>
      envelope({
        ...CONTEXT,
        sources: CONTEXT.sources.map((s) => ({ ...s, related: 'harbour ~ port' })),
        query: 'harbour release',
        advice: 'Local matches before model ranking.',
      }),
  });
  const byTestId = await renderWithMesa(<DecisionAssistancePanel session="aaaaaaaa" />, bridge);
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Test local recall"]'),
    'harbour release',
  );
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Test recall'),
  );
  expect(calls).toContainEqual([
    '--json',
    'decisions',
    'context',
    '--local',
    '--session',
    'aaaaaaaa',
    '--',
    'harbour release',
  ]);
  expect(text(byTestId, 'session-context-preview')).toContain('harbour release');
  expect(text(byTestId, 'session-context-preview')).toContain('Related harbour ~ port');
  expect(text(byTestId, 'session-context-preview')).toContain(excerpt);
  await click(byTestId('session-context-preview')[0]?.querySelector('button') ?? undefined);
  expect(text(byTestId, 'session-decisions')).toContain('Run Test recall again');
  expect(calls.filter((argv) => argv[2] === 'context')).toHaveLength(1);
});
