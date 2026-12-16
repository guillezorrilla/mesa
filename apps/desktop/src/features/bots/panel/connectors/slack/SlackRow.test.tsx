// @vitest-environment happy-dom
import type { SlackAsk, SlackStatus } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { click, envelope, failure, fakePlatform, fill } from '@/lib/testing';
import { button, named, openTab, showPanel } from '../../panelTesting';
import type { ConnectedSlack } from './slackWords';

beforeEach(() => localStorage.clear());
// A link followed here would load Slack's page into the test.
document.addEventListener('click', (event) => {
  if (event.target instanceof Element && event.target.closest('a')) event.preventDefault();
});

const APP = 'xapp-1-A0COVE-invented';
const BOT = 'xoxb-1-invented';
const connected: ConnectedSlack = {
  connected: true,
  status: 'connected',
  team: { id: 'T0COVE', name: 'Lantern Cove', url: 'https://lantern-cove.slack.com/' },
  bot: { id: 'U0HARBOR', name: 'harbor' },
  me: 'U0WREN',
  asks: true,
  askers: ['U0PEBBLE'],
  installed: true,
  listening: true,
  lastEvent: new Date(Date.now() - 4 * 60_000).toISOString(),
  defaultBot: 'scout',
};
const ask = (id: string, more: Partial<SlackAsk>): SlackAsk => ({
  id,
  at: new Date(Date.now() - 60_000).toISOString(),
  state: 'answered',
  bot: 'scout',
  user: { id: 'U0PEBBLE', name: 'Pebble' },
  channel: { id: 'C0COVE', url: 'https://lantern-cove.slack.com/archives/C0COVE' },
  ...more,
});

/** The Connectors tab with Slack as `first`, changed by `change`; `sent` is what went on stdin. */
async function show(
  first: SlackStatus,
  answers: Parameters<typeof showPanel>[1] = {},
  platform?: Parameters<typeof showPanel>[2],
) {
  let slack = first;
  const sent: (string | undefined)[] = [];
  const shown = await showPanel(
    {},
    {
      'slack status': () => envelope(slack),
      'slack manifest': () =>
        envelope({
          manifest: 'display_information:\n  name: Mesa\n',
          link: 'https://api.slack.com/apps?new_app=1',
        }),
      'slack askers': () =>
        envelope({
          me: { id: 'U0WREN', name: 'Wren' },
          askers: [{ id: 'U0PEBBLE', name: 'Pebble' }],
          asks: true,
        }),
      'slack asks': () => envelope([]),
      'slack connect': (_args, stdin) => {
        sent.push(stdin);
        slack = connected;
        return envelope({ team: connected.team, receipt: null });
      },
      ...answers,
    },
    platform,
  );
  await openTab('Connectors');
  return {
    ...shown,
    sent,
    change: (next: SlackStatus) => {
      slack = next;
    },
  };
}
const row = () =>
  [...document.querySelectorAll<HTMLElement>('[data-testid="connector-row"]')].find((each) =>
    each.textContent?.startsWith('Slack'),
  );
const input = (label: string) => named(label) as HTMLInputElement;
const submit = () =>
  document.querySelector<HTMLButtonElement>('[data-testid="slack-connect"]') ?? undefined;
/** Pastes `text` into `field`, as the clipboard does. */
const paste = (field: HTMLInputElement, text: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, text);
    field.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertFromPaste' }));
  });

const dialog = () => document.querySelector<HTMLElement>('[data-testid="slack-setup"]');
const shown = (step: string) =>
  dialog()?.querySelector<HTMLElement>(`[data-step="${step}"]`)?.hidden === false;
const link = (words: string) =>
  [...(dialog()?.querySelectorAll('a') ?? [])].find((a) => a.textContent?.includes(words))?.href;
const people = () =>
  envelope([
    { id: 'U0PEBBLE', name: 'Pebble' },
    { id: 'U0WREN', name: 'Wren' },
  ]);
const pick = async (name: string) => {
  const item = [...document.querySelectorAll<HTMLElement>('[cmdk-item]')];
  await click(item.find((each) => each.textContent === name));
};

test('not connected: one step at a time, each with its Slack page, and a name for an id', async () => {
  const asksFor: (string | undefined)[] = [];
  const { asked, sent } = await show(
    { connected: false, status: 'disconnected' },
    {
      'slack people': (_args, stdin) => {
        asksFor.push(stdin);
        return people();
      },
    },
  );
  expect(row()?.textContent).toBe('SlackNot connectedConnect');
  await click(button('Connect', row()));
  expect(dialog()?.textContent).toContain('Step 1 of 6');
  expect(link('Open Slack')).toBe('https://api.slack.com/apps?new_app=1');
  expect(shown('app')).toBe(false);
  await click(button('I created it'));
  expect([shown('create'), shown('app')]).toEqual([false, true]);
  expect(document.activeElement).toBe(input('app token'));

  // The other token is named as such, and goes nowhere.
  await paste(input('app token'), BOT);
  expect(dialog()?.textContent).toContain('That is not the app token: it starts with xapp-');
  await paste(input('app token'), APP);
  // The token names its app, so each page is that app's own.
  expect(shown('delayed')).toBe(true);
  expect(link('Event Subscriptions')).toBe('https://api.slack.com/apps/A0COVE/event-subscriptions');
  expect(link('OAuth')).toBe('https://api.slack.com/apps/A0COVE/oauth');
  await click(button('Next', dialog()?.querySelector('[data-step="delayed"]') ?? document));
  // Mesa cannot check it, so it is not said to be done.
  expect(dialog()?.textContent).not.toContain('is away, done');
  expect(dialog()?.textContent).toContain('Copy the app token, done');

  await paste(input('bot token'), BOT);
  expect(asksFor).toEqual([`${BOT}\n`]);
  expect(shown('me')).toBe(true);
  expect(submit()?.disabled).toBe(true);
  await pick('Wren');
  expect(shown('invite')).toBe(true);
  expect(submit()?.disabled).toBe(false);
  expect(document.activeElement).toBe(submit());
  expect([input('app token').type, input('bot token').type]).toEqual(['password', 'password']);

  await click(submit());
  expect(asked('slack connect')).toEqual([['slack', 'connect', '--me=U0WREN']]);
  expect(sent).toEqual([`${APP}\n${BOT}\n`]);
  expect(dialog()).toBeNull();
  expect(row()?.textContent).toContain('Connected2 people');
  expect(document.body.innerHTML).not.toContain(APP);
});

test('a bot token Slack refuses is asked for again, and with no list the id is typed', async () => {
  let answer: () => unknown = () => failure('Slack refused the bot token: invalid_auth', 'usage');
  await show({ connected: false, status: 'disconnected' }, { 'slack people': () => answer() });
  await click(button('Connect', row()));
  await click(button('I created it'));
  await paste(input('app token'), APP);
  await click(button('Next', dialog()?.querySelector('[data-step="delayed"]') ?? document));
  await paste(input('bot token'), BOT);
  expect(shown('bot')).toBe(true);
  expect(dialog()?.textContent).toContain('invalid_auth. Copy it again.');
  answer = () => failure('Slack did not list its people: missing_scope', 'internal');
  await paste(input('bot token'), `${BOT}2`);
  expect(dialog()?.textContent).not.toContain('invalid_auth');
  await fill(input('Your member id'), 'U0WREN');
  await click(button('Next', dialog()?.querySelector('[data-step="me"]') ?? document));
  expect(submit()?.disabled).toBe(false);
});

test('both token fields are cleared as they are sent, and stay so when Slack refuses them', async () => {
  let answer: (reply: unknown) => void = () => {};
  await show(
    { connected: false, status: 'disconnected' },
    { 'slack people': people, 'slack connect': () => new Promise((resolve) => (answer = resolve)) },
  );
  await click(button('Connect', row()));
  await click(button('I created it'));
  await paste(input('app token'), APP);
  await click(button('Next', dialog()?.querySelector('[data-step="delayed"]') ?? document));
  await paste(input('bot token'), BOT);
  await pick('Wren');
  await click(submit());
  expect([input('app token').value, input('bot token').value]).toEqual(['', '']);
  await act(async () => answer(failure('Slack refused the bot token: invalid_auth', 'usage')));
  expect(dialog()?.textContent).toContain('invalid_auth. Paste both tokens again.');
  expect([input('app token').value, input('bot token').value]).toEqual(['', '']);
  expect([shown('app'), submit()?.disabled]).toEqual([true, true]);
  // Who they are is kept, so the two tokens are all that is left.
  await paste(input('app token'), APP);
  await paste(input('bot token'), BOT);
  expect(submit()?.disabled).toBe(false);
});

test('connected and listening: how to ask, who may, and the last asks', async () => {
  const platform = fakePlatform();
  const asks = [
    ask('a1', {}),
    ask('a2', { state: 'failed', error: 'no-answer', bot: 'kelp', user: { id: 'U0GULL' } }),
    ...Array.from({ length: 10 }, (_, i) => ask(`b${i}`, {})),
  ];
  const { asked, change } = await show(
    {
      ...connected,
      lastGap: { from: '2026-01-02T09:10:00.000Z', to: '2026-01-03T11:17:00.000Z', missed: true },
    },
    {
      'slack asks': (args) => envelope(args.length > 3 ? { asks: false } : asks),
      'slack default': () => envelope({ defaultBot: 'scout' }),
      'slack disconnect': () => envelope({ removed: true, receipt: null }),
    },
    platform,
  );
  expect(row()?.textContent).toBe('Slack Connected2 people');
  await click(button('Slack', row()));
  expect(row()?.textContent).toContain(
    'Lantern Cove workspace, as @harbor, for every bot. Last mention 4m ago.',
  );
  expect(row()?.textContent).toMatch(
    /Last gap in listening: .* to .*\. Mentions sent then may not have arrived: ask again\./,
  );
  await click(named('Copy @harbor scout'));
  expect(platform.pasteboard).toEqual(['@harbor scout']);
  expect(named('Who can ask in Slack')?.textContent).toBe('YouPebbleU0PEBBLE Add a member id');
  expect(row()?.textContent).toContain('Asks run on this Mac with your access.');

  const shown = named('Recent asks from Slack')?.querySelectorAll(':scope > li');
  expect(shown).toHaveLength(10);
  expect(shown?.[0]?.textContent).toBe('PebbleU0PEBBLEOpen channel C0COVEAnswered1m');
  expect(shown?.[0]?.querySelector('a')?.href).toBe(ask('a1', {}).channel.url);
  expect(shown?.[1]?.textContent).toContain('U0GULL');
  expect(shown?.[1]?.textContent).toContain('Kelp: Failed');
  expect(shown?.[1]?.textContent).toContain('Its turn ended with no answer.');

  await click(button('Add a member id'));
  await fill(input('Their Slack member id'), 'U0GULL');
  await click(button('Add', input('Their Slack member id').form ?? document));
  await click(named('Remove Pebble'));
  expect(asked('slack askers').filter((args) => args[2] !== 'list')).toEqual([
    ['slack', 'askers', 'add', 'U0GULL'],
    ['slack', 'askers', 'remove', 'U0PEBBLE'],
  ]);
  await click(named('When no bot is named: Scout'));
  await click(document.querySelector<HTMLElement>('[cmdk-item]') ?? undefined);
  expect(asked('slack default')).toEqual([['slack', 'default', '--', 'scout']]);

  change({ ...connected, asks: false });
  await click(named('Asks from other people in Slack'));
  expect(asked('slack asks off')).toHaveLength(1);
  expect(row()?.textContent).toContain('Only you');
  expect(row()?.textContent).toContain('Asks are off: only you can ask.');

  await click(button('Disconnect Slack'));
  expect(asked('slack disconnect')).toHaveLength(0);
  change({ connected: false, status: 'disconnected' });
  await click(document.querySelector<HTMLElement>('[data-testid="disconnect-slack"]') ?? undefined);
  expect(asked('slack disconnect')).toHaveLength(1);
  expect(row()?.textContent).toBe('SlackNot connectedConnect');
});

test('connected and not listening says why, and starts again when that can help', async () => {
  const stopped = { at: '2026-01-02T09:10:00.000Z', reason: 'link_disabled' };
  const { asked, change } = await show(
    { ...connected, listening: false, stopped },
    { 'slack serve': () => envelope({ installed: true }) },
  );
  expect(row()?.textContent).toContain('Not listening');
  await click(button('Slack', row()));
  expect(row()?.textContent).toContain('Socket Mode is off for the app.');
  change({ ...connected, listening: false });
  await click(button('Start again'));
  expect(asked('slack serve')).toEqual([['slack', 'serve', '--install']]);
  expect(row()?.textContent).toContain('No connection to Slack now. Mesa keeps trying.');
  expect(button('Start again')).toBeUndefined();
});

test('a listener that just started reads as connected within seconds', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  try {
    const { change } = await show({ ...connected, listening: false });
    expect(row()?.textContent).toContain('Not listening');
    change(connected);
    await act(() => vi.advanceTimersByTimeAsync(3_000));
    expect(row()?.textContent).not.toContain('Not listening');
  } finally {
    vi.useRealTimers();
  }
});

test('needs reconnect opens the same steps, with only the tokens left to give', async () => {
  const { sent } = await show({
    ...connected,
    status: 'needs-reconnect',
    listening: false,
    error: 'token_revoked',
  });
  expect(row()?.closest('section')?.querySelector('h3')?.textContent).toBe('Not yet');
  expect(row()?.textContent).toContain('Needs a reconnect');
  await click(button('Slack', row()));
  expect(row()?.textContent).toContain("no longer takes the app's tokens (token_revoked)");
  await click(button('Reconnect', row()));
  expect(dialog()?.textContent).toContain('Step 2 of 6');
  await paste(input('app token'), APP);
  await paste(input('bot token'), BOT);
  await click(submit());
  expect(sent).toHaveLength(1);
  expect(row()?.textContent).toContain('Connected');
});
