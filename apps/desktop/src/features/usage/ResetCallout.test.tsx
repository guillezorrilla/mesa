// @vitest-environment happy-dom
import type { AgentLimits } from '@mesa/core';
import { expect, test } from 'vitest';
import { click, envelope, fakeBridge, renderWithMesa, toastTexts } from '@/lib/testing';
import { LimitRoster } from './LimitRoster';

const hit: AgentLimits = {
  agent: 'codex',
  name: 'Codex',
  plan: 'pro',
  at: new Date().toISOString(),
  source: 'poll',
  limits: [
    { label: '5-hour limit', kind: '5h', window: '5-hour', percent: 100 },
    { label: 'Weekly limit', kind: 'weekly', window: 'Weekly', percent: 47 },
  ],
  resetCredits: { available: 2, nextExpires: '2099-01-02T12:00:00.000Z' },
};
const render = (agent: AgentLimits, bridge = fakeBridge().bridge, onChanged = () => {}) =>
  renderWithMesa(
    <LimitRoster
      agents={[agent]}
      layout="detailed"
      shown="used"
      onLayout={() => {}}
      onShown={() => {}}
      refreshing={false}
      onRefresh={() => {}}
      onUsage={() => {}}
      onChanged={onChanged}
    />,
    bridge,
  );
const callout = () => document.querySelector('[data-testid="reset-callout"]');
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (item) => item.textContent?.trim() === label,
  );

test('the Codex row offers a reset only while a limit is hit and a credit exists', async () => {
  await render(hit);
  expect(callout()?.textContent).toContain('5-hour limit hit');
  expect(callout()?.textContent).toContain('2 resets available, next expires');
  await render({ ...hit, resetCredits: { available: 0 } });
  expect(callout()).toBeNull();
  await render({
    ...hit,
    limits: [{ label: '5-hour limit', kind: '5h', window: '5-hour', percent: 90 }],
  });
  expect(callout()).toBeNull();
  // A model's own week is not one a reset credit refills.
  await render({
    ...hit,
    limits: [
      {
        label: 'Weekly (Tide)',
        kind: 'weekly-model',
        model: 'Tide',
        window: 'Tide weekly',
        percent: 100,
      },
    ],
  });
  expect(callout()).toBeNull();
});

test('Use reset confirms what it spends, then spends one and says the outcome', async () => {
  let changed = 0;
  const { bridge, calls } = fakeBridge({
    'usage reset': () =>
      envelope({
        agent: 'codex',
        outcome: 'reset',
        words: "Codex's limits are reset; one reset credit was spent.",
        attempt: 'a1',
        retried: false,
      }),
  });
  const byTestId = await render(hit, bridge, () => changed++);
  await click(button('Use reset'));
  const dialog = document.querySelector('[data-testid="reset-dialog"]');
  expect(dialog?.textContent).toContain('Use a Codex reset?');
  expect(dialog?.textContent).toContain('Spends 1 of your 2 reset credits');
  expect(dialog?.textContent).toContain('cannot be undone');
  expect(dialog?.textContent).toContain('5-hour limit, 100% used');
  expect(dialog?.textContent).toContain('Left after1 reset');
  expect(dialog?.textContent).not.toContain("Don't ask again");
  const buttons = [...(dialog?.querySelectorAll('button') ?? [])].map((b) => b.textContent?.trim());
  expect(buttons.indexOf('Cancel')).toBeLessThan(buttons.indexOf('Use 1 reset'));
  expect(calls.some((args) => args.includes('reset'))).toBe(false);
  await click(button('Use 1 reset'));
  expect(calls.some((args) => args.join(' ').includes('usage reset codex --yes'))).toBe(true);
  expect(toastTexts(byTestId)).toContain(
    "Reset used. Codex's limits are reset; one reset credit was spent.",
  );
  expect(changed).toBe(1);
});

test('Cancel spends nothing', async () => {
  const { bridge, calls } = fakeBridge();
  await render(hit, bridge);
  await click(button('Use reset'));
  await click(button('Cancel'));
  expect(document.querySelector('[data-testid="reset-dialog"]')).toBeNull();
  expect(calls.some((args) => args.includes('reset'))).toBe(false);
});
