// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, testItem } from '@/lib/testing';
import { button, named, showPanel } from '../../panel/panelTesting';

beforeEach(() => localStorage.clear());

const items = [
  testItem(41, 'Pay button', {
    group: 'needsYou',
    needs: [
      {
        kind: 'gate',
        gate: { id: 'g1', task: 't-41', question: 'Metres?', options: ['yes', 'no'], at: '' },
      },
    ],
  } as never),
  testItem(42, 'Tide chart'),
  testItem(43, 'Buoy list'),
];
const at = (testId: string) =>
  document.querySelector<HTMLElement>(`[data-testid="${testId}"]`) ?? undefined;
const pick = async () => {
  await click(named('Select items'));
  for (const each of ['All in Needs you', 'All in Planned']) await click(named(each));
};
const close = async () => {
  await click(button('Close', document.querySelector('footer') ?? undefined));
  await click(button('As done'));
};

test('an item that asks something closes only once the person says so', async () => {
  const { asked } = await showPanel({ items }, { 'bots items close': () => envelope({}) });
  await pick();
  await close();
  expect(asked('bots items close')).toHaveLength(0);
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Pay button');
  await click(at('close-others'));
  expect(asked('bots items close')[0]).toEqual(expect.arrayContaining(['t-42', 't-43']));
  expect(asked('bots items close')[0]).not.toContain('t-41');
  expect(asked('bots items close')[0]).not.toContain('--unanswered');
});

test('the items that did not change are named with why, and stay selected', async () => {
  const { asked } = await showPanel(
    { items: items.slice(1) },
    {
      'bots items snooze': () =>
        envelope({
          items: [
            { id: 't-42', ok: true, result: {} },
            { id: 't-43', ok: false, error: { code: 'locked', message: 'it has a worker' } },
          ],
        }),
    },
  );
  await click(named('Select items'));
  await click(named('All in Planned'));
  await click(button('Snooze'));
  await click(button('1 week'));
  expect(asked('bots items snooze')[0]).toEqual(
    expect.arrayContaining(['--days=7', 't-42', 't-43']),
  );
  expect(named('Did not change')?.textContent).toBe('#43 it has a worker');
  expect(document.querySelector('footer [role="status"]')?.textContent).toBe('1 selected');
});
