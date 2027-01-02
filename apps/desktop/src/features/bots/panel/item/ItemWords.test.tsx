// @vitest-environment happy-dom
import type { BotItem, BotItemDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fill, itemGroups, press, testBot, testItem } from '@/lib/testing';
import { button, group, named, panel, scout, showPanel as show } from '../panelTesting';

beforeEach(() => localStorage.clear());

const field = () =>
  document.querySelector<HTMLInputElement>('input[aria-label="Find an item"]') as HTMLInputElement;
const planned = testItem(41, 'Pay button');
const detail = (item: BotItem): BotItemDetail => ({
  ...item,
  bot: 'scout',
  dependencies: [],
  gates: [],
  activity: [],
});
const answers = {
  'bots items show': () => envelope(detail(planned)),
  'bots items comment': () => envelope({ ...planned, comment: { as: 'message' } }),
};

test('a comment is sent from the foot of an open item, and a closed one has no box', async () => {
  const { asked } = await show({ items: [planned] }, answers);
  await click(button('#41', group('Planned') ?? document));
  const box = named('Comment') as HTMLTextAreaElement;
  await fill(box, 'Use metres');
  await press(box, 'Enter', { shiftKey: true });
  expect(asked('bots items comment')).toHaveLength(0);
  await press(box, 'Enter');
  expect(asked('bots items comment')[0]).toEqual(expect.arrayContaining(['t-41', 'Use metres']));
  expect(box.value).toBe('');
  document.body.innerHTML = '';
  const closed = testItem(41, 'Pay button', { group: 'closed', state: 'succeeded' });
  await show({ items: [closed] }, { 'bots items show': () => envelope(detail(closed)) });
  await click(button('#41', group('Closed') ?? document));
  expect(named('Comment')).toBeUndefined();
});

test('Cmd+F in the panel finds an item, and going back from it keeps the words', async () => {
  const found = testItem(7, 'Tide chart', { group: 'closed', state: 'succeeded' });
  const { asked } = await show(
    { items: [planned] },
    {
      'bots items show': () => envelope(detail(found)),
      'bots items': (args) =>
        envelope(
          itemGroups(
            'scout',
            args.some((arg) => arg.startsWith('--search=')) ? [found] : [planned],
          ),
        ),
    },
  );
  await press(panel() ?? document.body, 'f', { metaKey: true });
  await fill(field(), 'tide');
  await expect.poll(() => asked('bots items --search=tide').length).toBe(1);
  await expect.poll(() => group('Closed')?.textContent).toContain('Tide chart');
  await click(button('#7', group('Closed') ?? document));
  await click(button('Back to Scout'));
  expect(field().value).toBe('tide');
  await click(named('Close search'));
  expect(group('Planned')).not.toBeNull();
});

test('an item is handed to another bot or to the person, and says what its worker does', async () => {
  const running = testItem(41, 'Pay button', {
    group: 'inProgress',
    state: 'running',
    worker: 'bbbbbbbb',
    workers: [{ id: 'bbbbbbbb', name: 'Fix the clock', state: 'working' }],
  });
  const { asked } = await show(
    { items: [running] },
    {
      'bots list': () => envelope([scout, testBot('reef')]),
      'bots items show': () => envelope(detail(running)),
      'bots items hand': () =>
        envelope({ ...running, handed: { from: 'scout', to: 'reef', worker: 'bbbbbbbb' } }),
    },
  );
  await click(button('#41', group('In progress') ?? document));
  await click(named('State: In progress'));
  await click(button('Hand over', document.querySelector('[role="menu"]') ?? document));
  const dialog = document.querySelector('[data-testid="hand-over"]');
  expect(dialog?.textContent).toContain('Fix the clock keeps working on it under Scout');
  expect(dialog?.querySelector('[data-testid="choice-scout"]')).toBeNull();
  await click(dialog?.querySelector<HTMLElement>('[data-testid="choice-reef"]') ?? undefined);
  await click(
    document.querySelector<HTMLElement>('[data-testid="confirm-hand-over"]') ?? undefined,
  );
  expect(asked('bots items hand')[0]).toEqual(expect.arrayContaining(['--to=reef', 't-41']));
});
