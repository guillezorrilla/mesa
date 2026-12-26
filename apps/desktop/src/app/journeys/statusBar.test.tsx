// @vitest-environment happy-dom
import type { AgentLimits, Config } from '@mesa/core';
import { act } from 'react';
import { afterEach, expect, test } from 'vitest';
import { click, envelope, fakeBridge, press, renderWithMesa } from '@/lib/testing';
import { App } from '../App';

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
/** Focuses an agent's chip and waits out its details' delay. */
const focusChip = (agent: string) =>
  act(async () => {
    chip(agent)?.focus();
    await new Promise((done) => setTimeout(done, 200));
  });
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
  // Compact unless set otherwise: each agent's logo and its 5-hour window alone.
  expect(chip('claude')?.querySelector('[data-logo="claude"]')).not.toBeNull();
  expect(chip('claude')?.textContent).toBe('38%');
  expect(chip('codex')?.textContent).toBe('12%');
  // An installed agent with no numbers shows its status, never zero.
  expect(chip('antigravity')?.getAttribute('aria-label')).toBe(
    'Antigravity plan limit: Not signed in',
  );
  // A stale reading is dimmed, and its details give its age.
  expect(chip('claude')?.className).not.toContain('opacity-60');
  expect(chip('codex')?.className).toContain('opacity-60');
  await focusChip('codex');
  expect(text('limit-details-codex')).toContain('5-hour12% used');
  expect(text('limit-details-codex')).toContain('Balance 140 credits');
  expect(text('limit-details-codex')).toContain('Read 42m ago');
  await click(button('Refresh all'));
  expect(calls.some((args) => args.join(' ').includes('usage limits --refresh'))).toBe(true);

  await click(chip('claude'));
  const rows = [...document.querySelectorAll('[data-testid^="roster-"]')].map((row) =>
    row.getAttribute('data-testid'),
  );
  expect(rows).toEqual(['roster-claude', 'roster-codex', 'roster-antigravity']);
  expect(text('roster-claude')).toContain('resets in 2h 0m');
  expect(text('roster-claude')).toContain('5-hour38%');
  expect(text('roster-claude')).not.toContain('Weekly');
  expect(text('roster-antigravity')).toContain('Not signed in');
  expect(text('limit-roster')).toContain('Tightest first · read 1 to 42m ago');
  expect(button('Refresh all')).toBeDefined();
  await click(document.querySelector<HTMLElement>('[role="radio"][value="detailed"]') ?? undefined);
  expect(
    calls.some((args) =>
      args.join(' ').includes('config set -- appearance.statusBarLayout "detailed"'),
    ),
  ).toBe(true);
  await click(button('Open Usage'));
  expect(document.querySelector('[aria-label="Plan limits"]')).not.toBeNull();
});

test('Compact shows the 5-hour limit, not a higher Weekly, until Weekly is used up', async () => {
  const reading = (weekly: number): AgentLimits => {
    const week = { label: 'Weekly limit', kind: 'weekly', window: 'Weekly', percent: weekly };
    const five = { label: '5-hour limit', kind: '5h', window: '5-hour', percent: 3 };
    return { ...claude, limits: [five, week], tightest: week };
  };
  const agents = [reading(11), { ...reading(100), agent: 'codex', name: 'Codex' }];
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.textContent).toBe('3%');
  expect(chip('codex')?.textContent).toBe('100%');
  expect(chip('codex')?.dataset.tone).toBe('red');
  // The popover still shows the tightest.
  await click(chip('claude'));
  expect(text('roster-claude')).toContain('Weekly11%');
});

test('a limit at 80 percent takes the warning mark', async () => {
  const hot = {
    ...claude,
    limits: [{ label: 'Current session', kind: '5h', window: '5-hour', percent: 82 }],
  };
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [hot] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.dataset.tone).toBe('amber');
  expect(chip('claude')?.querySelector('svg.text-state-waiting')).not.toBeNull();
});

test('a limit at 95 percent takes the red mark', async () => {
  const full = {
    ...claude,
    limits: [{ label: 'Current session', kind: '5h', window: '5-hour', percent: 96 }],
  };
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [full] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.dataset.tone).toBe('red');
  expect(chip('claude')?.querySelector('svg.text-destructive')).not.toBeNull();
});

test('wide and Detailed, a chip shows every window; % left counts what is left; a hidden agent has no chip', async () => {
  atWidth(1400);
  const config = await withAppearance({
    statusBarLayout: 'detailed',
    statusBarPercent: 'remaining',
    statusBarHidden: ['codex'],
  });
  const { bridge } = fakeBridge({
    config: () => envelope(config),
    'usage limits': () => envelope({ agents: [claude, codex] }),
  });
  await renderWithMesa(<App />, bridge);
  expect(chip('claude')?.textContent).toBe('5-hour62%Weekly79%');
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
  expect(chip('claude')?.textContent).toBe('38%');
  expect(chip('codex')).toBeUndefined();
  await click(button("1 more agents' plan limits"));
  expect(text('limit-roster')).toContain('Codex');
});

test('with no reading the chip opens the roster with its status, never zero', async () => {
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [signedOut] }) });
  await renderWithMesa(<App />, bridge);
  expect(chip('antigravity')?.textContent).toBe('?');
  await click(chip('antigravity'));
  expect(text('roster-antigravity')).toContain('Not signed in');
  expect(text('roster-antigravity')).not.toContain('0%');
});

test('an agent with no numbers shows its status in its details on focus', async () => {
  const { bridge } = fakeBridge({
    'usage limits': () => envelope({ agents: [{ ...signedOut, at: iso(-120_000) }] }),
  });
  await renderWithMesa(<App />, bridge);
  expect(chip('antigravity')?.title).toBe('');
  await focusChip('antigravity');
  expect(text('limit-details-antigravity')).toContain('Not signed in');
  expect(text('limit-details-antigravity')).toContain('Checked 2m ago');
  expect(text('limit-details-antigravity')).not.toContain('%');
});

test('the details and the roster say a failed check, older windows and those reset since', async () => {
  const kept: AgentLimits = {
    ...codex,
    limits: [
      ...(codex.limits ?? []),
      {
        label: 'Weekly limit (Tide)',
        kind: 'weekly-model',
        model: 'Tide',
        window: 'Tide weekly',
        percent: 9,
        at: iso(-3 * 3_600_000),
      },
    ],
    resetSince: ['Weekly'],
    balanceAt: iso(-3 * 3_600_000),
    poll: { status: 'not-signed-in', reason: 'Not signed in' },
  };
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [kept] }) });
  await renderWithMesa(<App />, bridge);
  const says = (where: string) => {
    expect(text(where)).toContain('Last check: Not signed in');
    expect(text(where)).toContain('Tide weekly read 3h ago');
    expect(text(where)).toContain('Weekly: reset since the last reading');
    expect(text(where)).toContain('Balance 140 credits, read 3h ago');
  };
  await focusChip('codex');
  says('limit-details-codex');
  await click(chip('codex'));
  await click(document.querySelector<HTMLElement>('[role="radio"][value="detailed"]') ?? undefined);
  expect(text('roster-codex')).toContain('Last check: Not signed in');
  expect(text('roster-codex')).toContain('Weekly: reset since the last reading');
});

test('Escape in the popover gives the focus back to its chip, its details staying closed', async () => {
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [claude, codex] }) });
  await renderWithMesa(<App />, bridge);
  await click(chip('codex'));
  const roster = document.querySelector('[data-testid="limit-roster"]');
  expect(roster?.contains(document.activeElement)).toBe(true);
  await press(document.activeElement, 'Escape');
  await act(async () => new Promise((done) => setTimeout(done, 250)));
  expect(document.querySelector('[data-testid="limit-roster"]')).toBeNull();
  expect(document.activeElement).toBe(chip('codex'));
  expect(text('limit-details-codex')).toBe('');
  // Left and focused again, it opens them.
  await focusChip('claude');
  expect(text('limit-details-claude')).toContain('5-hour');
});

test('Open Usage does not give the focus back to the chip', async () => {
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [claude] }) });
  await renderWithMesa(<App />, bridge);
  await click(chip('claude'));
  await click(button('Open Usage'));
  await act(async () => new Promise((done) => setTimeout(done, 250)));
  expect(document.activeElement).not.toBe(chip('claude'));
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
