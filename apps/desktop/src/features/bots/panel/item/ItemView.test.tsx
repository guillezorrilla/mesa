// @vitest-environment happy-dom
import type { BotItemDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fill, testItem } from '@/lib/testing';
import { button, group, home, named, panel, showPanel as show, worker } from '../panelTesting';

beforeEach(() => localStorage.clear());

const at = (minute: number) => new Date(Date.UTC(2026, 11, 15, 9, minute)).toISOString();
const gate = {
  id: 'g-1',
  task: 't-41',
  question: 'Wait 100 ms?',
  options: ['Yes', 'No'],
  recommend: 'No',
  by: 'aaaaaaaa',
  at: at(20),
};
const listed = testItem(41, 'Pay button ignores the first tap', {
  group: 'needsYou',
  state: 'blocked',
  unread: true,
  links: [{ url: 'https://github.com/lantern-cove/web/pull/1287', kind: 'pull-request' }],
  workers: [{ id: 'bbbbbbbb', name: 'Fix the clock', state: 'waiting-question' }],
  needs: [{ kind: 'gate', gate }],
});
const item: BotItemDetail = {
  ...listed,
  bot: 'scout',
  dependencies: [],
  gates: [gate],
  activity: [
    { at: at(2), kind: 'added', by: 'aaaaaaaa', to: 'pending' },
    { at: at(2), kind: 'state', from: 'pending', to: 'ready' },
    { at: at(3), kind: 'state', from: 'ready', to: 'running' },
    { at: at(4), kind: 'started', by: 'aaaaaaaa', worker: 'bbbbbbbb', workerName: 'Fix the clock' },
    {
      at: at(9),
      kind: 'link',
      url: 'https://github.com/lantern-cove/web/pull/1287',
      link: 'pull-request',
    },
    { at: at(20), kind: 'gate', by: 'aaaaaaaa', gate: 'g-1', text: 'Wait 100 ms?' },
  ],
};
const answers = {
  'bots items show': () => envelope(item),
  'bots items seen': () => envelope({ ...item, unread: false }),
  'bots items set': () => envelope({ ...item, state: 'cancelled' }),
  'gates resolve': () => envelope({ ...gate, option: 'No' }),
};
const open = async () => {
  const shown = await show({ sessions: [home, worker], items: [listed] }, answers);
  await click(button('Pay button', group('Needs you') ?? document));
  return shown;
};

test('what an item asks is pinned without the last words of the chat', async () => {
  const said = { ...home, lastReply: { text: 'The moon chart is done.', at: at(30) } };
  await show({ sessions: [said, worker], items: [listed] }, answers);
  await click(button('Pay button', group('Needs you') ?? document));
  expect(panel()?.textContent).toContain('Wait 100 ms?');
  expect(panel()?.textContent).not.toContain('The moon chart is done.');
});

test('an item opens in the place of the lists with all that happened to it, and goes back', async () => {
  const { asked, views } = await open();
  expect(panel()?.querySelector('h2')?.textContent).toContain('#41 Pay button');
  expect(panel()?.textContent).toContain('Added in Home chat');
  expect(panel()?.textContent).toContain('It is so, with a test');
  // A start says the move to In progress it made.
  const lines = [...(named('Activity')?.querySelectorAll('li p:first-child') ?? [])];
  expect(lines.map((line) => line.textContent)).toEqual([
    'Added this item',
    'Started Fix the clock',
    'Linked web#1287 to this item',
    'Asked you about this item',
  ]);
  expect(named('Activity')?.querySelectorAll('time')).toHaveLength(4);
  expect(asked('bots items seen').length).toBeGreaterThan(0);
  await click(button('Fix the clock', named('Workers and links')));
  expect(views.at(-1)).toEqual({ kind: 'session', id: 'bbbbbbbb' });
  await click(button('Back to Scout'));
  expect(group('Needs you')).not.toBeNull();
});

test('its question is pinned below and says what is replied to; its state is moved from the menu', async () => {
  const { asked } = await open();
  const ask = named('Needs you');
  expect(button('No', ask)?.textContent).toContain('Recommended');
  expect(ask?.textContent).toContain('Replying to Wait 100 ms?');
  await fill(ask?.querySelector('input'), 'Only on iOS');
  await click(button('Send', ask));
  expect(asked('gates resolve')[0]).toEqual(expect.arrayContaining(['g-1', 'Only on iOS']));
  await click(named('State: Needs you'));
  await click(button('Cancelled', document.querySelector('[role="menu"]') ?? document));
  await click(document.querySelector<HTMLElement>('[data-testid="close-all"]') ?? undefined);
  expect(asked('bots items set')[0]).toEqual(expect.arrayContaining(['cancelled']));
});

test('a finding shows advice separately from done and can become a plan without starting work', async () => {
  const finding = testItem(45, 'Unusual water level', {
    group: 'findings',
    itemKind: 'finding',
    nextStep: 'Compare the upstream gauge readings.',
  });
  const { asked } = await show(
    { items: [finding] },
    {
      'bots items show': () =>
        envelope({ ...finding, bot: 'scout', dependencies: [], gates: [], activity: [] }),
      'bots items set': () => envelope({ ...finding, group: 'planned' }),
    },
  );
  await click(
    group('Findings')?.querySelector<HTMLElement>('[data-testid="item-row"]') ?? undefined,
  );
  expect(panel()?.querySelector('h2')?.textContent).toContain(finding.title);
  expect(named('Suggested next step')?.textContent).toContain(finding.nextStep);
  expect(button('Copy suggestion')).toBeDefined();
  expect(asked('bots ask')).toHaveLength(0);
  await click(named('State: Finding'));
  await click(button('Move to Planned', document.querySelector('[role="menu"]') ?? document));
  expect(asked('bots items set')[0]).toEqual(expect.arrayContaining(['kind', 'planned']));
  expect(asked('worker')).toHaveLength(0);
});

test('an earlier finding asks for advice only on request and keeps untrusted text out of the prompt', async () => {
  const finding = testItem(46, 'Untrusted title', { group: 'findings', itemKind: 'finding' });
  const { asked } = await show(
    { items: [finding] },
    {
      'bots items show': () =>
        envelope({ ...finding, bot: 'scout', dependencies: [], gates: [], activity: [] }),
      'bots ask': () => envelope({}),
    },
  );
  await click(
    group('Findings')?.querySelector<HTMLElement>('[data-testid="item-row"]') ?? undefined,
  );
  expect(panel()?.querySelector('h2')?.textContent).toContain(finding.title);
  expect(asked('bots ask')).toHaveLength(0);
  await click(button('Ask for a suggestion'));
  const prompt = asked('bots ask')[0]?.at(-1);
  expect(prompt).toContain('mesa bots items set 46 next');
  expect(prompt).not.toContain('Untrusted title');
  expect(asked('bots items set')).toHaveLength(0);
});
