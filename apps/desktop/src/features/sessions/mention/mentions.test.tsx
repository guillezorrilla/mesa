// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { type Bots, BotsContext } from '@/features/bots/useBots';
import { envelope, failure, fakeBridge, managedRow, renderWithMesa, testBot } from '@/lib/testing';
import { ChatComposer } from '../chat/composer/ChatComposer';
import { complete, mentioned, mentionQuery } from './mentions';
import { useAskMentioned } from './useAskMentioned';

const bots = [testBot('scout'), testBot('tide-watch')];
const home = managedRow('aaaaaaaa', { bot: 'scout', home: true });
const context = { bots, sessions: [home] } as unknown as Bots;

test('a mention is what follows an @ that starts a word, and completes in place', () => {
  expect(mentionQuery('ask @sc', 7)).toBe('sc');
  expect(mentionQuery('me@here', 7)).toBeUndefined();
  expect(mentionQuery('ask @scout now', 14)).toBeUndefined();
  expect(complete('ask @sc now', 7, 'scout')).toEqual({ text: 'ask @scout now', caret: 11 });
  expect(complete('@t', 2, 'tide-watch')).toEqual({ text: '@tide-watch ', caret: 12 });
});

test('only a bot named whole is mentioned, not a file that starts with its name', () => {
  const names = (text: string) => mentioned(text, bots).map(({ name }) => name);
  expect(names('@scout, and @tide-watch.')).toEqual(['scout', 'tide-watch']);
  expect(names('@scout/notes.md @scout.md @scouting me@scout')).toEqual([]);
});

const key = (field: Element, name: string) =>
  act(async () => {
    field.dispatchEvent(
      new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }),
    );
  });

test('the @ menu offers bots and the files of the project; Enter completes, then sends', async () => {
  const { bridge, calls } = fakeBridge({
    'files search': () =>
      envelope({ hits: [{ path: 'docs/tides.md', line: 1, preview: '' }], truncated: false }),
  });
  const onSend = vi.fn();
  await renderWithMesa(
    <BotsContext value={context}>
      <ChatComposer
        sessionId="aaaaaaaa"
        acting={false}
        files={{ project: 'lantern-cove' }}
        onSend={onSend}
      />
    </BotsContext>,
    bridge,
  );
  const field = document.querySelector('textarea') as HTMLTextAreaElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      field,
      'ask @tid',
    );
    field.setSelectionRange(8, 8);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const offered = () => [...document.querySelectorAll('[cmdk-item]')].map((n) => n.textContent);
  await vi.waitFor(() => expect(offered()).toEqual(['tide-watch', 'docs/tides.md']));
  expect(calls.at(-1)).toEqual(expect.arrayContaining(['files', 'search', 'lantern-cove', 'tid']));
  await key(field, 'Enter');
  expect(field.value).toBe('ask @tide-watch ');
  expect(offered()).toEqual([]);
  expect(onSend).not.toHaveBeenCalled();
  await key(field, 'Enter');
  expect(onSend.mock.calls[0]?.[0]).toBe('ask @tide-watch ');
});

test('a sent prompt asks the other bots it mentions, and says which one was not', async () => {
  const held: { ask?: ReturnType<typeof useAskMentioned> } = {};
  function Probe() {
    held.ask = useAskMentioned();
    return null;
  }
  const { bridge, calls } = fakeBridge({
    'bots ask': () => envelope({ sent: true }),
  });
  await renderWithMesa(
    <BotsContext value={context}>
      <Probe />
    </BotsContext>,
    bridge,
  );
  expect(await held.ask?.('aaaaaaaa', '@scout look')).toBeUndefined();
  expect(await held.ask?.('aaaaaaaa', '@scout ask @tide-watch')).toEqual({
    text: 'Asked Tide watch too.',
    tone: 'confirmation',
  });
  const asked = calls.filter((c) => c.includes('ask'));
  expect(asked).toHaveLength(1);
  expect(asked[0]).toEqual(expect.arrayContaining(['tide-watch', '@scout ask @tide-watch']));
});

test('a bot that could not be asked is an alert', async () => {
  const held: { ask?: ReturnType<typeof useAskMentioned> } = {};
  function Probe() {
    held.ask = useAskMentioned();
    return null;
  }
  const { bridge } = fakeBridge({ 'bots ask': () => failure('no agent', 'agent_unavailable') });
  await renderWithMesa(
    <BotsContext value={context}>
      <Probe />
    </BotsContext>,
    bridge,
  );
  expect(await held.ask?.('bbbbbbbb', '@scout look')).toEqual({
    text: 'Scout was not asked: no agent.',
    tone: 'alert',
  });
});
