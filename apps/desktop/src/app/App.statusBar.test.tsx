// @vitest-environment happy-dom
import type { AgentLimits, Config } from '@mesa/core';
import { expect, test } from 'vitest';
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
  limits: [{ label: '5-hour limit', kind: '5h', window: '5-hour', percent: 12 }],
  tightest: { label: '5-hour limit', kind: '5h', window: '5-hour', percent: 12 },
};
const signedOut: AgentLimits = {
  agent: 'antigravity',
  name: 'Antigravity',
  status: 'not-signed-in',
};
const chip = (agent: string) =>
  document.querySelector<HTMLButtonElement>(`[data-testid="limit-chip-${agent}"]`);
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );

test('the status bar shows a chip per agent with a reading, under the workspace, on every screen', async () => {
  const { bridge, calls } = fakeBridge({
    'usage limits': () => envelope({ agents: [claude, codex, signedOut] }),
  });
  await renderWithMesa(<App />, bridge);
  const bar = document.querySelector('[data-testid="status-bar"]');
  expect(bar?.className).toContain('h-6');
  expect(chip('claude')?.getAttribute('aria-label')).toBe(
    'Claude Code plan limit, 38 percent used',
  );
  expect(chip('codex')?.textContent).toBe('X12%');
  // An agent with no reading shows no chip.
  expect(chip('antigravity')).toBeNull();
  // A stale reading is dimmed, and its details give its age.
  expect(chip('claude')?.className).not.toContain('opacity-60');
  expect(chip('codex')?.className).toContain('opacity-60');
  await click(chip('codex'));
  const details = document.querySelector('[data-testid="limit-details-codex"]');
  expect(details?.textContent).toContain('5-hour12% used');
  expect(details?.textContent).toContain('Read 42m ago');
  await click(button('Refresh Codex'));
  expect(calls.some((args) => args.join(' ').includes('usage limits --refresh'))).toBe(true);
  await click(chip('claude'));
  const claudeDetails = document.querySelector('[data-testid="limit-details-claude"]');
  expect(claudeDetails?.textContent).toContain('Claude Codemax');
  expect(claudeDetails?.textContent).toContain('5-hour38% used');
  expect(claudeDetails?.textContent).toContain('Resets in 2h 0m');
  expect(claudeDetails?.textContent).toContain('Weekly21% used');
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

test('no reading leaves the bar empty, and the setting off hides it while limits are still read', async () => {
  const { bridge } = fakeBridge({ 'usage limits': () => envelope({ agents: [signedOut] }) });
  await renderWithMesa(<App />, bridge);
  expect(document.querySelector('[data-testid="status-bar"]')?.children.length).toBe(0);

  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const off = { ...base, appearance: { ...base.appearance, statusBar: false } };
  const hidden = fakeBridge({
    config: () => envelope(off),
    'usage limits': () => envelope({ agents: [claude] }),
  });
  document.body.innerHTML = '';
  await renderWithMesa(<App />, hidden.bridge);
  expect(document.querySelector('[data-testid="status-bar"]')).toBeNull();
  expect(hidden.calls.some((args) => args.join(' ').endsWith('usage limits'))).toBe(true);
});
