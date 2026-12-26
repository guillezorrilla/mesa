// @vitest-environment happy-dom
import type { BotDashboard } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope } from '@/lib/testing';
import { button, named, openTab, panel, showPanel } from './panelTesting';

beforeEach(() => localStorage.clear());

const at = new Date().toISOString();
const both: BotDashboard = {
  bot: 'scout',
  path: 'bots/scout/dashboard.md',
  draft: { text: '# Harbour health\n\nGreen days: **9**', at },
  kept: { text: '# Harbour health\n\nGreen days: **4**', at },
};

async function dashboard(first: BotDashboard, after: BotDashboard) {
  let current = first;
  const answer = () => {
    current = after;
    return envelope({ ...after, receipt: null });
  };
  const shown = await showPanel(
    {},
    {
      'bots dashboard': () => envelope(current),
      'bots dashboard keep': answer,
      'bots dashboard discard': answer,
    },
  );
  await openTab('Dashboard');
  return shown;
}

test('a new version is a draft beside the kept one until it is kept', async () => {
  const { byTestId, asked } = await dashboard(both, { ...both, draft: null, kept: both.draft });
  expect(byTestId('bot-dashboard')[0]?.querySelector('h1')?.textContent).toBe('Harbour health');
  expect(byTestId('bot-dashboard')[0]?.textContent).toContain('9');
  expect(panel()?.textContent).toContain('Kept today');
  const version = named('Version');
  await click(button('Kept', version));
  expect(byTestId('bot-dashboard')[0]?.textContent).toContain('4');
  expect(button('Keep')).toBeUndefined();
  await click(button('Draft', version));
  await click(button('Keep'));
  expect(asked('bots dashboard keep')).toHaveLength(1);
  expect(byTestId('bot-dashboard')[0]?.textContent).toContain('9');
  expect(named('Version')).toBeUndefined();
});

test('with none yet it says so, and a discarded first draft leaves none', async () => {
  const none = { ...both, draft: null, kept: null };
  const { byTestId } = await dashboard({ ...both, kept: null }, none);
  expect(named('Version')).toBeUndefined();
  await click(button('Discard'));
  expect(byTestId('bot-dashboard')).toHaveLength(0);
  expect(panel()?.textContent).toContain('Scout has no dashboard yet');
});
