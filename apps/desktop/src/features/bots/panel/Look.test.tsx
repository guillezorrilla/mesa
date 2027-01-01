// @vitest-environment happy-dom
import type { BotLook } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { choose, click, envelope, testLook } from '@/lib/testing';
import { button, group, named, openPage, showPanel } from './panelTesting';

beforeEach(() => localStorage.clear());

const at = new Date().toISOString();
const suggestion = (id: string, title: string) => ({
  id,
  at,
  title,
  source: 'pull-request' as const,
  why: 'It has waited since Monday.',
  ask: `Help me: ${title}`,
  url: 'https://github.com/acme/lantern-cove/pull/7',
});
const found = testLook('scout', {
  every: 'twice',
  last: { at, outcome: 'found' },
  suggestions: [suggestion('s2', 'Review the tide table'), suggestion('s1', 'Fix the gauge')],
});

function open(first: BotLook, suggest?: (text: string) => boolean) {
  let look = first;
  const without = (id?: string) => {
    look = { ...look, suggestions: look.suggestions.filter((each) => each.id !== id) };
    return look;
  };
  return showPanel(
    { suggest },
    {
      'bots look': () => envelope(look),
      'bots look start': (args) => {
        const taken = look.suggestions.find(({ id }) => id === args.at(-1));
        without(args.at(-1));
        return envelope(taken);
      },
      'bots look dismiss': (args) => envelope(without(args.at(-1))),
      'bots look schedule': (args) => {
        look = { ...look, every: args.at(-1) as BotLook['every'] };
        return envelope(look);
      },
      'bots look now': () => {
        look = { ...found, every: look.every };
        return envelope(look);
      },
    },
  );
}

test('Start puts the ask in the message box unsent, and Dismiss takes one away', async () => {
  const box: string[] = [];
  const { asked } = await open(found, (text) => box.push(text) > 0);
  const first = named('Suggestion: Review the tide table');
  expect(first?.textContent).toContain('It has waited since Monday.');
  expect(first?.querySelector('a')?.href).toBe('https://github.com/acme/lantern-cove/pull/7');
  await click(button('Start', first));
  expect(box).toEqual(['Help me: Review the tide table']);
  expect(named('Suggestion: Review the tide table')).toBeUndefined();
  await click(button('Dismiss', named('Suggestion: Fix the gauge')));
  expect(asked('bots look dismiss')).toEqual([['bots', 'look', 'dismiss', '--', 'scout', 's1']]);
  expect(group('Suggestions')).toBeNull();
  // Nothing was sent to the bot.
  expect(asked('send')).toEqual([]);
  expect(asked('bots ask')).toEqual([]);
});

test('a suggestion stays while the message box holds a draft', async () => {
  const { asked } = await open(found, () => false);
  await click(button('Start', named('Suggestion: Fix the gauge')));
  expect(document.body.textContent).toContain('Your message has a draft');
  expect(asked('bots look start')).toEqual([]);
});

test('it is off until switched on, then says when, how often and what to look for', async () => {
  const { asked } = await open(testLook('scout'));
  await openPage('Schedule');
  const looks = group('Looks around') ?? undefined;
  expect(named('Look around')?.getAttribute('aria-checked')).toBe('false');
  expect(asked('bots look schedule')).toEqual([]);
  await click(named('Look around'));
  expect(asked('bots look schedule')[0]).toEqual([
    'bots',
    'look',
    'schedule',
    '--',
    'scout',
    'morning',
  ]);
  await click(button('Look around', looks));
  expect(looks?.textContent).toContain('What it costs a week shows after its first look.');
  await choose(named('How often it looks'), '4h');
  expect(asked('bots look schedule')[1]?.at(-1)).toBe('4h');
  await click(looks?.querySelector('[role="checkbox"]') ?? undefined);
  expect(asked('bots look schedule')[2]).toContain('--weekdays=off');
  await click(button('Look now', looks));
  expect(asked('bots look now')).toHaveLength(1);
});

test('a bot whose agent cannot be held to reading cannot turn it on', async () => {
  await open(testLook('scout', { readsOnly: false }));
  await openPage('Schedule');
  expect(named('Look around')?.hasAttribute('disabled')).toBe(true);
  expect(group('Looks around')?.textContent).toContain('cannot hold');
});
