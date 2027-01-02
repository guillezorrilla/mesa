// @vitest-environment happy-dom
import type { PersonNeed } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  click,
  envelope,
  fakeBridge,
  itemGroups,
  managedRow,
  press,
  renderWithMesa,
  testBot,
  testItem,
} from '@/lib/testing';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { show } from '../botsFixture';
import { BotsContext, useBots } from '../useBots';
import { NeedsYouScreen } from './NeedsYouScreen';

beforeEach(() => localStorage.clear());

const at = '2026-12-31T09:00:00.000Z';
const gate = {
  id: 'gate-1',
  question: 'Which tide table?',
  options: ['North', 'South'],
  recommend: 'North',
  state: 'open',
  at,
};
const NEEDS = [
  {
    id: 't-4',
    bot: 'scout',
    title: 'Pick a tide table',
    session: 'cccccccc',
    at,
    kind: 'item',
    item: testItem(4, 'Pick a tide table', {
      group: 'needsYou',
      needs: [{ kind: 'gate', gate: gate as never }],
    }),
  },
  {
    id: 'p1',
    bot: 'reef',
    title: 'It helps',
    at,
    kind: 'proposal',
    proposal: {
      id: 'p1',
      bot: 'reef',
      kind: 'goal',
      from: null,
      to: { text: 'Charts stay right' },
      widens: false,
      reason: 'It helps',
      at,
      expiresAt: '2027-01-07T09:00:00.000Z',
      state: 'open',
      summary: 'goal: Charts stay right',
    },
  },
] satisfies PersonNeed[];

async function open() {
  let needs: PersonNeed[] = NEEDS;
  const views: WorkspaceView[] = [];
  const sessions = [managedRow('cccccccc', { bot: 'scout', home: true })];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([testBot('scout'), testBot('reef')]),
    'bots needs': () => envelope({ needs }),
    'bots items': ([, , , verb]) =>
      envelope(
        verb === 'show'
          ? { ...NEEDS[0]?.item, bot: 'scout', dependencies: [], gates: [gate], activity: [] }
          : itemGroups('scout', []),
      ),
    'bots apply': () => {
      needs = needs.slice(0, 1);
      return envelope({});
    },
  });
  function Screen() {
    const bots = useBots({ sessions, navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={bots}>
        <NeedsYouScreen />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  return { rows: () => byTestId('need-row'), views, calls };
}

test('every bot is in one list, moved through and answered with the keys alone', async () => {
  const { rows, calls } = await open();
  expect(rows().map((row) => row.getAttribute('aria-label'))).toEqual([
    'Scout: Pick a tide table',
    'Reef: It helps',
  ]);
  await act(async () => rows()[0]?.focus());
  await press(document.activeElement, 'Enter');
  expect(document.activeElement?.textContent).toContain('North');
  await press(document.activeElement, 'Escape');
  expect(document.activeElement).toBe(rows()[0]);
  await press(document.activeElement, 'ArrowDown');
  expect(document.activeElement).toBe(rows()[1]);
  await press(document.activeElement, 'Enter');
  expect(document.activeElement?.textContent).toBe('Apply');
  await click(document.activeElement as HTMLElement);
  expect(calls.filter(([, , verb]) => verb === 'apply')).toHaveLength(1);
  expect(rows()).toHaveLength(1);
  expect(document.activeElement).toBe(rows()[0]);
});

test('an item opens whole in the place of the list, which Back shows again', async () => {
  const { rows } = await open();
  const named = (name: string) =>
    [...document.querySelectorAll('button')].find((each) => each.textContent?.includes(name));
  await click(named('Pick a tide table'));
  expect(rows()).toHaveLength(0);
  await expect.poll(() => named('Back to Needs you')).toBeTruthy();
  await click(named('Back to Needs you'));
  expect(rows()).toHaveLength(2);
});

test('the bot of a row opens the chat it asked in', async () => {
  const { views } = await open();
  await click(document.querySelector('[aria-label="Open Scout\'s chat"]') as HTMLElement);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
});

test('the sidebar counts what waits from every bot, and shows nothing at none', async () => {
  const needsYou = (count: number) => ({ needsYou: { count, sessions: [] } });
  const some = await show([testBot('scout', needsYou(2)), testBot('reef', needsYou(1))]);
  const row = some.byTestId('sidebar-needs-you')[0] as HTMLElement;
  expect(row.textContent).toBe('Needs you3');
  await click(row);
  expect(some.views).toEqual([{ kind: 'needs-you' }]);
  const none = await show([testBot('scout')]);
  expect(none.byTestId('sidebar-needs-you')).toHaveLength(0);
});
