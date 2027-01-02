// @vitest-environment happy-dom
import type { BotItem } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, failure, fill, testItem } from '@/lib/testing';
import { button, group, named, panel, showPanel } from '../../panelTesting';

beforeEach(() => localStorage.clear());

const AT = '2026-12-15T09:00:00.000Z';
const URL = 'https://github.com/lantern-cove/web/pull/12';
const dialog = () => document.querySelector<HTMLElement>('[data-testid="discard-finding"]');
const confirm = () =>
  document.querySelector<HTMLButtonElement>('[data-testid="confirm-discard-finding"]') ?? undefined;

/** Scout's panel with finding #45, as `over` changes it. */
const show = (over: Partial<BotItem> = {}, answers: Parameters<typeof showPanel>[1] = {}) => {
  const finding = testItem(45, 'High water', {
    group: 'findings',
    itemKind: 'finding',
    nextStep: 'Read the gauge',
    ...over,
  });
  return showPanel(
    { items: [finding] },
    {
      'bots items show': () =>
        envelope({ ...finding, bot: 'scout', dependencies: [], gates: [], activity: [] }),
      'bots items close': () => envelope(finding),
      'bots items fixes': () => envelope({ bot: 'scout', fixes: [], failed: [] }),
      ...answers,
    },
  );
};
const open = () =>
  click(document.querySelector<HTMLElement>('[data-testid="item-row"]') ?? undefined);

test('a finding is discarded with a reason, from its card or its state', async () => {
  const { asked } = await show();
  await open();
  await click(named('State: Finding'));
  const menu = document.querySelector('[role="menu"]') ?? document;
  expect(button('Cancelled', menu)).toBeUndefined();
  await click(button('Discard...', menu));
  expect(confirm()?.disabled).toBe(true);
  await click(button('Cancel', dialog() ?? document));
  expect(asked('bots items close')).toHaveLength(0);
  await click(button('Discard', named('Suggested next step')));
  await click(dialog()?.querySelector<HTMLElement>('[data-testid="choice-wont-fix"]') ?? undefined);
  await fill(dialog()?.querySelector('textarea'), ' The gauge is retired ');
  await click(confirm());
  expect(asked('bots items close')[0]).toEqual(
    expect.arrayContaining(['--as=wont-fix', '--reason=The gauge is retired', 't-45']),
  );
  expect(dialog()).toBeNull();
});

test('a discard that fails is said in the dialog', async () => {
  await show({}, { 'bots items close': () => failure('#45 has a worker on it', 'usage') });
  await open();
  await click(button('Discard', named('Suggested next step')));
  await click(
    dialog()?.querySelector<HTMLElement>('[data-testid="choice-duplicate"]') ?? undefined,
  );
  await click(confirm());
  expect(dialog()?.textContent).toContain('#45 has a worker on it');
});

test.each<[string, Partial<BotItem>, string, string]>([
  [
    'recovered',
    { group: 'closed', state: 'succeeded', outcome: 'recovered', reason: 'Run 9 passed' },
    'State: Recovered',
    'Run 9 passed',
  ],
  [
    'discarded',
    { group: 'closed', state: 'cancelled', outcome: 'not-valid', reason: 'A test gauge' },
    'State: Discarded: not valid',
    'A test gauge',
  ],
  ['back', { cameBack: { at: AT, text: 'Run 10 failed' } }, 'State: Finding', 'Run 10 failed'],
  [
    'waiting for proof',
    { fix: { state: 'merged', url: URL, at: AT } },
    'State: Finding',
    'web#12 is merged. The finding closes when a check that includes it passes.',
  ],
  [
    'doubted',
    { unconfirmed: 3, confirmed: { at: AT, text: 'Run 8 failed' } },
    'State: Finding',
    'The last 3 checks did not see it.',
  ],
  [
    'a duplicate',
    { group: 'closed', state: 'cancelled', outcome: 'duplicate', duplicateOf: 41 },
    'State: Discarded: duplicate',
    'It repeats #41',
  ],
])('a finding that is %s says so', async (_, over, state, words) => {
  await show(over);
  await open();
  expect(named(state)).toBeDefined();
  expect(panel()?.textContent).toContain(words);
  // Old advice is gone once it ended or its fix merged.
  const old = over.group === 'closed' || over.fix?.state === 'merged';
  expect(!!panel()?.textContent?.includes('Read the gauge')).toBe(!old);
  expect(!!named('Suggested next step')).toBe(over.group !== 'closed');
});

test('a fix in review is read again and shows in the list; a merged one is settled', async () => {
  const { asked } = await show({ fix: { state: 'open', url: URL }, fixPending: true });
  expect(group('Findings')?.textContent).toContain('Fix in review: web#12');
  expect(asked('bots items fixes')).toHaveLength(1);
  const merged = await show({ fix: { state: 'merged', url: URL, at: AT } });
  expect(merged.asked('bots items fixes')).toHaveLength(0);
});

test('a doubted finding is checked again by its id, and the person is told where the answer comes', async () => {
  const { asked } = await show({ unconfirmed: 3 }, { 'bots items check': () => envelope({}) });
  expect(group('Findings')?.textContent).toContain('Not seen by the last 3 checks');
  await open();
  await click(button('Check again', named('Suggested next step')));
  expect(asked('bots items check')[0]).toEqual(expect.arrayContaining(['t-45']));
  expect(document.body.textContent).toContain('Scout is checking it again');
});

test('a finding is snoozed from its state, and waits in its own folded group', async () => {
  const { asked } = await show({}, { 'bots items snooze': () => envelope({}) });
  await open();
  await click(named('State: Finding'));
  await click(button('Snooze'));
  await click(button('1 week'));
  expect(asked('bots items snooze')[0]).toEqual(expect.arrayContaining(['--days=7', 't-45']));
  await show({ snoozedUntil: '2099-01-01T09:00:00.000Z' });
  expect(group('Findings')).toBeNull();
  expect(group('Snoozed')?.textContent).not.toContain('High water');
  await click(button('Snoozed', group('Snoozed') ?? document));
  expect(group('Snoozed')?.textContent).toContain('High water');
});

test('a duplicate opens the finding that covers it', async () => {
  const { asked } = await show({
    group: 'closed',
    state: 'cancelled',
    outcome: 'duplicate',
    duplicateOf: 41,
  });
  await open();
  await click(button('#41'));
  expect(asked('bots items show').at(-1)).toEqual(expect.arrayContaining(['41']));
});
