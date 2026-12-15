// @vitest-environment happy-dom
import type { AgentLimits, Config } from '@mesa/core';
import { act } from 'react';
import { afterEach, expect, test } from 'vitest';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { App } from './App';

const now = Date.now();
const iso = (ms: number) => new Date(now + ms).toISOString();
const claude: AgentLimits = {
  agent: 'claude',
  name: 'Claude Code',
  plan: 'max',
  at: iso(-60_000),
  limits: [
    { label: 'Current session', kind: '5h', window: '5-hour', percent: 38, resets: iso(7_230_000) },
    { label: 'Current week (all models)', kind: 'weekly', window: 'Weekly', percent: 21 },
  ],
  tightest: { label: 'Current session', kind: '5h', window: '5-hour', percent: 38 },
};
const codex: AgentLimits = {
  agent: 'codex',
  name: 'Codex',
  at: iso(-42 * 60_000),
  balance: '140',
  limits: [{ label: '5-hour limit', kind: '5h', window: '5-hour', percent: 12 }],
  tightest: { label: '5-hour limit', kind: '5h', window: '5-hour', percent: 12 },
};
const signedOut: AgentLimits = {
  agent: 'antigravity',
  name: 'Antigravity',
  status: 'not-signed-in',
};
const chip = (agent: string) =>
  document.querySelector<HTMLButtonElement>(`[data-testid="limit-chip-${agent}"]`) ?? undefined;
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );
const text = (testId: string) =>
  document.querySelector(`[data-testid="${testId}"]`)?.textContent ?? '';
const width = window.innerWidth;
const atWidth = (px: number) =>
  Object.defineProperty(window, 'innerWidth', { value: px, configurable: true });
afterEach(() => atWidth(width));
const withAppearance = async (appearance: Partial<Config['appearance']>) => {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  return { ...base, appearance: { ...base.appearance, ...appearance } };
};

test('the status bar shows a chip per agent with a reading; focus shows its details, a click the roster', async () => {
  const { bridge, calls } = fakeBridge({
    'usage limits': () => envelope({ agents: [claude, codex, signedOut] }),
    'config set': (args) => envelope({ path: args.at(-2), value: args.at(-1) }),
  });
  await renderWithMesa(<App />, bridge);
  expect(document.querySelector('[data-testid="status-bar"]')?.className).toContain('h-6');
  expect(chip('claude')?.getAttribute('aria-label')).toBe(
    'Claude Code plan limit, 38 percent used',
  );
  // Below 1100 px the bar is Compact: the tightest window alone.
  expect(chip('claude')?.textContent).toBe('C38%');
  expect(chip('codex')?.textContent).toBe('X12%');
  // An installed agent with no numbers shows its status, never zero.
  expect(chip('antigravity')?.getAttribute('aria-label')).toBe(
    'Antigravity plan limit: Not signed in',
  );
  // A stale reading is dimmed, and its details give its age.
  expect(chip('claude')?.className).not.toContain('opacity-60');
  expect(chip('codex')?.className).toContain('opacity-60');
  await act(async () => {
    chip('codex')?.focus();
    await new Promise((done) => setTimeout(done, 200));
  });
  expect(text('limit-details-codex')).toContain('5-hour12% used');
  expect(text('limit-details-codex')).toContain('Balance 140 credits');
  expect(text('limit-details-codex')).toContain('Read 42m ago');
  await click(button('Refresh Codex'));
  expect(calls.some((args) => args.join(' ').includes('usage limits --refresh'))).toBe(true);

  await click(chip('claude'));
  const rows = [...document.querySelectorAll('[data-testid^="roster-"]')].map((row) =>
    row.getAttribute('data-testid'),
  );
  expect(rows).toEqual(['roster-claude', 'roster-codex', 'roster-antigravity']);
  expect(text('roster-claude')).toContain('resets in 2h 0m');
  expect(text('roster-claude')).toContain('5-hour38%');
  expect(text('roster-claude')).toContain('Weekly21%');
  expect(text('roster-antigravity')).toContain('Not signed in');
  expect(text('limit-roster')).toContain('Tightest first · read 1 to 42m ago');
  expect(button('Refresh all')).toBeDefined();
  await click(document.querySelector<HTMLElement>('[role="radio"][value="compact"]') ?? undefined);
  expect(
    calls.some((args) =>
      args.join(' ').includes('config set -- appearance.statusBarLayout "compact"'),
    ),
  ).toBe(true);
  await click(button('Open Usage'));
  expect(document.querySelector('[aria-label="Plan limits"]')).not.toBeNull();
});

test('a limit at 80 percent takes the warning tint and mark', async () => {
  const hot = {
    ...claude,
    tightest: { label: 'Current session', kind: '5h', window: '5-hour', percent: 82 },
  };
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [hot] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.dataset.tone).toBe('amber');
  expect(chip('claude')?.className).toContain('bg-state-waiting/15');
  expect(chip('claude')?.querySelector('svg')).not.toBeNull();
});

test('a limit at 95 percent takes the red tint', async () => {
  const full = {
    ...claude,
    tightest: { label: 'Current session', kind: '5h', window: '5-hour', percent: 96 },
  };
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [full] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.dataset.tone).toBe('red');
  expect(chip('claude')?.className).toContain('bg-destructive/15');
});

test('wide and Detailed, a chip shows every window; % left counts what is left; a hidden agent has no chip', async () => {
  atWidth(1400);
  const config = await withAppearance({
    statusBarPercent: 'remaining',
    statusBarHidden: ['codex'],
  });
  const { bridge } = fakeBridge({
    config: () => envelope(config),
    'usage limits': () => envelope({ agents: [claude, codex] }),
  });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.textContent).toBe('C5-hour62%Weekly79%');
  expect(chip('claude')?.getAttribute('aria-label')).toBe(
    'Claude Code plan limit, 62 percent left',
  );
  expect(chip('codex')).toBeUndefined();
  await click(chip('claude'));
  expect(text('roster-codex')).toContain('5-hour88%');
});

test('in a narrow window the bars go, then chips fold into +N, the tightest kept', async () => {
  atWidth(110);
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [claude, codex] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.textContent).toBe('C38%');
  expect(chip('codex')).toBeUndefined();
  await click(button("1 more agents' plan limits"));
  expect(text('limit-roster')).toContain('Codex');
});

test('with no reading the chip opens the roster with its status, never zero', async () => {
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [signedOut] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('antigravity')?.textContent).toBe('A?');
  await click(chip('antigravity'));
  expect(text('roster-antigravity')).toContain('Not signed in');
  expect(text('roster-antigravity')).not.toContain('0%');
});

test('the setting off hides the bar while limits are still read', async () => {
  const off = await withAppearance({ statusBar: false });
  const hidden = fakeBridge({
    config: () => envelope(off),
    'usage limits': () => envelope({ agents: [claude] }),
  });
  await renderWithMesa(<App />, hidden.bridge);
  expect(document.querySelector('[data-testid="status-bar"]')).toBeNull();
  expect(hidden.calls.some((args) => args.join(' ').endsWith('usage limits'))).toBe(true);
});
