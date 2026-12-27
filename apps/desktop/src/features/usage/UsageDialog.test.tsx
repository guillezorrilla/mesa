// @vitest-environment happy-dom
import type { Config, UsageReport, WeeklyRewind } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  choose,
  click,
  envelope,
  fakeBridge,
  managedRow,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { UsageDialog } from './UsageDialog';

const zero = {
  events: 0,
  input: 0,
  output: 0,
  cacheRead: 0,
  cacheWrite: 0,
  estimatedCostUsd: 0,
  excluded: 0,
};
const opus = {
  events: 3,
  input: 8,
  output: 204,
  cacheRead: 178_600,
  cacheWrite: 28_600,
  estimatedCostUsd: 0.27,
  excluded: 0,
};
const day = (date: string, models: UsageReport['breakdown'] = []) => ({
  day: date,
  totals: models.length ? opus : zero,
  models,
});
/** Thirty quiet days, then one with an invented model's usage. */
const used: UsageReport = {
  rows: [],
  unknown: [],
  periods: { today: zero, '7d': opus, '30d': opus, '90d': opus, month: opus },
  daily: [
    ...Array.from({ length: 29 }, (_, i) => day(`2026-08-${String(i + 1).padStart(2, '0')}`)),
    day('2026-09-26', [{ agent: 'claude', model: 'opus-5-5', totals: opus }]),
  ],
  breakdown: [{ agent: 'claude', model: 'opus-5-5', totals: opus }],
  agents: [{ agent: 'claude', totals: opus }],
  alerts: [],
};
const text = (id: string, byTestId: (id: string) => HTMLElement[]) =>
  byTestId(id)[0]?.textContent ?? '';
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );

test('the dialog shows period cards, the daily chart by model, agents, and days that open', async () => {
  const { bridge } = fakeBridge({ usage: () => envelope(used) });
  const byTestId = await renderWithMesa(
    <UsageDialog open onOpenChange={() => {}} onSession={() => {}} />,
    bridge,
  );
  const panel = () => text('usage-panel', byTestId);
  expect(panel()).toContain('Usage and estimated costs');
  expect(panel()).toContain('Today$0.00');
  expect(panel()).toContain('Last 7 days$0.27');
  expect(panel()).toContain('$0.27 over 30 days');
  expect(document.querySelector('[aria-label="Legend"]')?.textContent).toBe('opus-5-5');
  expect(document.querySelector('[aria-label="Cost by agent"]')?.textContent).toContain(
    '8 in / 204 out / 28.6k cache-w / 178.6k cache-r',
  );
  await click(button('Sat, Sep 26opus-5-5207.4k tokens$0.27'));
  expect(document.querySelector('[aria-label="Daily usage and cost"]')?.textContent).toContain(
    'Claude Code8 in / 204 out / 28.6k cache-w / 178.6k cache-r',
  );
  await click(button('Tokens'));
  expect(panel()).toContain('207.4k over 30 days');
  expect(document.querySelector('[aria-label="Legend"]')?.textContent).toBe(
    'InputOutputCache WriteCache Read',
  );
});

test('the cost chart names models beyond the palette in the legend and on hover', async () => {
  const models = Array.from({ length: 10 }, (_, index) => ({
    agent: 'codex' as const,
    model: `new-model-${index}`,
    totals: { ...opus, estimatedCostUsd: index + 1 },
  }));
  const report = {
    ...used,
    breakdown: models,
    daily: [
      day('2026-08-25', models),
      ...used.daily.slice(0, -1),
      day('2026-09-26', models.slice(-2)),
    ],
  };
  const { bridge } = fakeBridge({ usage: () => envelope(report) });
  await renderWithMesa(<UsageDialog open onOpenChange={() => {}} onSession={() => {}} />, bridge);
  const legend = document.querySelector('[aria-label="Legend"]');
  expect(legend?.textContent).toBe('new-model-8new-model-9');
  await act(async () => {
    button('Sat, Sep 26: $19.00')?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
  });
  const tooltip = document.querySelector('[aria-label="Daily usage chart"] [role="tooltip"]');
  expect(tooltip?.textContent).toContain('new-model-8$9.00new-model-9$10.00Total$19.00');
  await click(button('90d'));
  const crowded = button('Tue, Aug 25: $55.00');
  await act(async () => crowded?.focus());
  const breakdown = document.querySelector('[aria-label="Daily usage chart"] [role="tooltip"]');
  expect(crowded?.getAttribute('aria-describedby')).toBe(breakdown?.id);
  expect(breakdown?.textContent).toContain('new-model-9$10.00Total$55.00');
  expect(breakdown?.textContent?.match(/new-model-\d+/g)).toEqual(models.map((row) => row.model));
});

test('partial totals show what is priced, how many sessions they leave out, and hide empty models', async () => {
  const unpriced = { ...opus, estimatedCostUsd: null, excluded: 1 };
  // Core's totals for the day: Opus priced, the Codex session unpriced and one session not read.
  const partial = { ...opus, excluded: 2 };
  const models: UsageReport['breakdown'] = [
    { agent: 'claude', model: 'opus-5-5', totals: opus },
    { agent: 'claude', model: '<synthetic>', totals: { ...zero, events: 1 } },
    { agent: 'codex', model: 'gpt-invented', totals: unpriced },
  ];
  const report: UsageReport = {
    ...used,
    unknown: [{ session: 'abcdefgh', reason: 'claude usage is unavailable' }],
    periods: { today: partial, '7d': partial, '30d': partial, '90d': partial, month: partial },
    daily: [...used.daily.slice(0, -1), { day: '2026-09-26', totals: partial, models }],
    breakdown: models,
    agents: [
      { agent: 'claude', totals: opus },
      { agent: 'codex', totals: unpriced },
    ],
  };
  const { bridge } = fakeBridge({ usage: () => envelope(report) });
  const byTestId = await renderWithMesa(
    <UsageDialog open onOpenChange={() => {}} onSession={() => {}} />,
    bridge,
  );
  const panel = text('usage-panel', byTestId);
  expect(panel).toContain('Today$0.27+excludes 2 sessions');
  expect(panel).toContain('Last 30 days$0.27+excludes 2 sessions');
  expect(panel).not.toContain('Unknown');
  expect(panel).toContain(
    'No list price: gpt-invented. Add one under usage.prices in the profile config. Not read: 1 session (claude usage is unavailable).',
  );
  const agents = document.querySelector('[aria-label="Cost by agent"]')?.textContent ?? '';
  expect(agents).not.toContain('<synthetic>');
  expect(agents).toContain('gpt-invented8 in / 204 out / 28.6k cache-w / 178.6k cache-rn/a');
  expect(document.querySelector('[aria-label="Cost alerts"]')?.textContent?.trim()).toBe(
    'Cost alertsOffSet up',
  );
});

test('agent rows take their names from core, Antigravity included', async () => {
  const row = { agent: 'antigravity' as const, model: 'gemini-invented', totals: opus };
  const report: UsageReport = {
    ...used,
    daily: [...used.daily.slice(0, -1), day('2026-09-26', [row])],
    breakdown: [row],
    agents: [{ agent: 'antigravity', totals: opus }],
  };
  const { bridge } = fakeBridge({ usage: () => envelope(report) });
  await renderWithMesa(<UsageDialog open onOpenChange={() => {}} onSession={() => {}} />, bridge);
  expect(document.querySelector('[aria-label="Cost by agent"]')?.textContent).toContain(
    'Antigravity CLI',
  );
  await click(button('Sat, Sep 26gemini-invented207.4k tokens$0.27'));
  expect(document.querySelector('[aria-label="Daily usage and cost"]')?.textContent).toContain(
    'Antigravity CLI8 in',
  );
});

test('cost alerts show progress, save every changed limit, and preview without spending', async () => {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const config = {
    ...base,
    usage: {
      dailyAlertUsd: 1,
      weeklyAlertUsd: 0,
      monthlyAlertUsd: 0,
      limitWarnAt: 80,
      limits: { antigravity: 'on' },
      prices: {},
    },
  };
  const reached: UsageReport = {
    ...used,
    periods: { ...used.periods, today: { ...zero, estimatedCostUsd: 1.5 } },
    alerts: [{ period: 'today', thresholdUsd: 1, knownCostUsd: 1.5 }],
  };
  const { bridge, calls } = fakeBridge({
    usage: () => envelope(reached),
    config: () => envelope(config),
    'config set': () => envelope({ path: 'usage.weeklyAlertUsd', value: 2 }),
  });
  const byTestId = await renderWithMesa(
    <UsageDialog open onOpenChange={() => {}} onSession={() => {}} />,
    bridge,
  );
  const alerts = () => document.querySelector('[aria-label="Cost alerts"]')?.textContent ?? '';
  expect(alerts()).toContain('Reached: $1.50 of $1.00');
  expect(alerts()).toContain('No alert configured');
  expect(button('Save')?.disabled).toBe(true);
  const weekly = document.querySelector<HTMLInputElement>('#usage-weeklyAlertUsd');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(weekly, '2');
    weekly?.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(button('Save'));
  const sets = calls.filter((args) => args[1] === 'config' && args[2] === 'set');
  expect(sets.map((args) => args.slice(-2))).toEqual([['usage.weeklyAlertUsd', '2']]);
  await click(button('Preview alert'));
  expect(toastTexts(byTestId).at(-1)).toContain('Preview: known estimated daily cost');
});

test('usage scope shows the selected session period totals', async () => {
  const retained: UsageReport['rows'][number] = {
    id: 'claude:old:message',
    session: 'oldold01',
    agent: 'claude',
    nativeSessionId: '00000000-0000-4000-8000-000000000009',
    at: '2026-09-24T12:00:00.000Z',
    source: 'claude-transcript',
    tokens: { input: 5, output: 0, cacheRead: 0, cacheWrite: 0, cacheWrite5m: 0, cacheWrite1h: 0 },
    priceVersion: null,
    estimatedCostUsd: null,
  };
  const report = (cost: number, rows: UsageReport['rows'] = []): UsageReport => {
    const spent = { ...zero, estimatedCostUsd: cost };
    return {
      ...used,
      rows,
      periods: { today: spent, '7d': spent, '30d': spent, '90d': spent, month: spent },
    };
  };
  const { bridge, calls } = fakeBridge({
    sessions: () => envelope([managedRow('abcdefgh', { name: 'Lantern' })]),
    usage: (args) =>
      envelope(
        args.includes('abcdefgh')
          ? report(7)
          : args.includes('oldold01')
            ? report(5, [retained])
            : report(12, [retained]),
      ),
  });
  const byTestId = await renderWithMesa(
    <UsageDialog open onOpenChange={() => {}} onSession={() => {}} />,
    bridge,
  );
  const today = () => text('usage-panel', byTestId).match(/Today(\$[\d.]+)/)?.[1];
  expect(today()).toBe('$12.00');
  const scope =
    document.querySelector<HTMLSelectElement>('[aria-label="Usage scope"]') ?? undefined;
  expect(scope?.textContent).toContain('oldold01 (retained usage)');
  await choose(scope, 'abcdefgh');
  expect(today()).toBe('$7.00');
  // A single session's cost has no profile alerts to set.
  expect(document.querySelector('[aria-label="Cost alerts"]')).toBeNull();
  await choose(scope, 'oldold01');
  expect(today()).toBe('$5.00');
  expect(calls.some((args) => args.join(' ').includes('usage --session abcdefgh'))).toBe(true);
  expect(calls.some((args) => args.join(' ').includes('usage --session oldold01'))).toBe(true);
});

test('weekly rewind loads when opened, then opens the exact note and session evidence', async () => {
  const rewind: WeeklyRewind = {
    from: '2026-09-18',
    through: '2026-09-24',
    timezone: 'UTC',
    notes: [
      {
        id: '01TEST00000000000000000001',
        kind: 'decision',
        at: '2026-09-24T11:00',
        summary: 'Choose a safe route',
        path: 'receipts/2026/09/decision.md',
      },
    ],
    sessions: [
      {
        id: 'aaaaaaaa',
        name: 'Build lantern',
        project: 'lantern-cove',
        agent: 'claude',
        endedAt: '2026-09-24T11:30:00.000Z',
        state: 'done',
      },
    ],
    usage: { ...zero, input: null, output: null, estimatedCostUsd: null, excluded: 1 },
    missing: ['aaaaaaaa: native session id is not available'],
  };
  const opened: string[] = [];
  const { bridge, calls } = fakeBridge({
    usage: () => envelope(used),
    rewind: () => envelope(rewind),
    'vault open': () => envelope({ opened: true, method: 'uri', target: 'obsidian://open' }),
  });
  const byTestId = await renderWithMesa(
    <UsageDialog open onOpenChange={() => {}} onSession={(id) => opened.push(id)} />,
    bridge,
  );
  expect(calls.some((args) => args[1] === 'rewind')).toBe(false);
  await click(button('Weekly rewind'));
  await act(async () => {});
  const buttons = byTestId('weekly-rewind')[0]?.querySelectorAll('button');
  await click(buttons?.[0]);
  await click(buttons?.[1]);
  expect(
    calls.some((args) => args.join(' ').includes('vault open -- receipts/2026/09/decision.md')),
  ).toBe(true);
  expect(opened).toEqual(['aaaaaaaa']);
  expect(byTestId('weekly-rewind')[0]?.textContent).toContain('Missing data');
});

test('plan limits show a column per agent, a stale reading with Refresh, and no reading yet', async () => {
  const now = Date.now();
  const iso = (ms: number) => new Date(now + ms).toISOString();
  const limits = {
    agents: [
      {
        agent: 'claude',
        name: 'Claude Code',
        plan: 'max',
        at: iso(-2 * 60_000),
        limits: [
          {
            label: 'Current session',
            kind: '5h',
            window: '5-hour',
            percent: 38,
            resets: iso(2 * 3_600_000 + 14 * 60_000 + 30_000),
          },
          {
            label: 'Current week (Opus)',
            kind: 'weekly-model',
            model: 'Opus',
            window: 'Opus weekly',
            percent: 82,
            resets: iso(4 * 86_400_000),
          },
        ],
      },
      {
        agent: 'codex',
        name: 'Codex',
        at: iso(-42 * 60_000),
        balance: '140',
        limits: [{ label: '5-hour limit', kind: '5h', window: '5-hour', percent: 12 }],
      },
      { agent: 'antigravity', name: 'Antigravity', status: 'not-signed-in' },
    ],
  };
  const { bridge, calls } = fakeBridge({
    usage: () => envelope(used),
    'usage limits': () => envelope(limits),
  });
  await renderWithMesa(<UsageDialog open onOpenChange={() => {}} onSession={() => {}} />, bridge);
  const column = (agent: string) =>
    document.querySelector(`[data-testid="limits-${agent}"]`)?.textContent ?? '';
  expect(column('claude')).toContain('Claude Codemax');
  expect(column('claude')).toContain('5-hour38% used');
  expect(column('claude')).toContain('Resets in 2h 14m');
  expect(column('claude')).not.toContain('Refresh');
  const opus = document.querySelector('[aria-label="Opus weekly: 82% used"]');
  expect(opus?.className).toContain('bg-state-waiting');
  expect(column('codex')).toContain('Balance 140 credits');
  expect(column('codex')).toContain('Read 42m ago.Refresh');
  expect(column('antigravity')).toContain('AntigravityNo reading yetNot signed in');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[data-testid="limits-codex"] button')].find(
      (item) => item.textContent === 'Refresh',
    ),
  );
  expect(calls.some((args) => args.join(' ').includes('usage limits --refresh'))).toBe(true);
});
