// @vitest-environment happy-dom
import type { Config } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fakeBridge, managedRow, renderWithMesa } from '@/lib/testing';
import { SlackTip } from './SlackTip';

beforeEach(() => localStorage.clear());

const later = (n: number) =>
  managedRow(`aaaaaa${10 + n}`, { startedAt: new Date(Date.now() + n * 1000).toISOString() });

async function show(n: number, onboarding: Partial<Config['onboarding']>, connected = false) {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const { bridge, calls } = fakeBridge({
    config: () => envelope({ ...base, onboarding: { ...base.onboarding, ...onboarding } }),
    'config set': () => envelope({}),
    'slack status': () => envelope({ connected, status: connected ? 'connected' : 'disconnected' }),
    'slack manifest': () =>
      envelope({ manifest: 'name: Mesa', link: 'https://api.slack.com/apps' }),
  });
  const byTestId = await renderWithMesa(<SlackTip row={later(n)} />, bridge);
  return { byTestId, calls };
}

test('the fifteenth new session offers Slack once, after Chat was, and only while not connected', async () => {
  const { terminal } = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  expect(terminal.sessionView).toBe('terminal');
  const due = { slackTip: 'pending', chatTip: 'dismissed' } as const;
  // Mesa looks first, so the sessions after it are new.
  for (let n = 1; n < 15; n += 1) expect((await show(n, due)).byTestId('slack-offer')).toEqual([]);
  expect((await show(15, due)).byTestId('slack-offer')).toHaveLength(1);
  expect((await show(16, { ...due, chatTip: 'pending' })).byTestId('slack-offer')).toEqual([]);
  const connected = await show(16, due, true);
  expect(connected.byTestId('slack-offer')).toEqual([]);
  expect(connected.calls.some((args) => args.includes('onboarding.slackTip'))).toBe(true);
  expect((await show(16, { ...due, slackTip: 'dismissed' })).byTestId('slack-offer')).toEqual([]);

  const { byTestId, calls } = await show(16, due);
  const press = (name: string) =>
    click([...document.querySelectorAll('button')].find((b) => b.textContent === name));
  expect(byTestId('slack-offer')[0]?.textContent).toContain('Ask your bots from Slack');
  await press('Connect Slack');
  expect(byTestId('slack-offer')).toEqual([]);
  expect(byTestId('slack-setup')).toHaveLength(1);
  await press('Cancel');
  expect(byTestId('slack-setup')).toEqual([]);
  expect(calls.filter((args) => args[2] === 'set').map((args) => args.slice(-2))).toEqual([
    ['onboarding.slackTip', '"dismissed"'],
  ]);
});
