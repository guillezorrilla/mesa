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
  for (let n = 1; n < 15; n += 1) expect((await show(n, due)).byTestId('slack-tip')).toEqual([]);
  expect((await show(15, due)).byTestId('slack-tip')).toHaveLength(1);
  expect((await show(16, { ...due, chatTip: 'pending' })).byTestId('slack-tip')).toEqual([]);
  expect((await show(16, due, true)).byTestId('slack-tip')).toEqual([]);
  expect((await show(16, { ...due, slackTip: 'dismissed' })).byTestId('slack-tip')).toEqual([]);

  const { byTestId, calls } = await show(16, due);
  const tip = byTestId('slack-tip')[0];
  expect(tip?.textContent).toContain('Ask your bots from Slack');
  await click(
    [...(tip?.querySelectorAll('button') ?? [])].find((b) => b.textContent === 'Connect Slack'),
  );
  expect(byTestId('slack-setup')).toHaveLength(1);
  await click(tip?.querySelector<HTMLElement>('[aria-label="Close tip"]') ?? undefined);
  expect(byTestId('slack-tip')).toEqual([]);
  expect(calls.filter((args) => args[2] === 'set').map((args) => args.slice(-2))).toEqual([
    ['onboarding.slackTip', '"dismissed"'],
  ]);
});
