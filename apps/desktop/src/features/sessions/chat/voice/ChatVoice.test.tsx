// @vitest-environment happy-dom
import type { ChatMessage, PendingPrompt, TreeRow } from '@mesa/core';
import { act, useState } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
  click,
  envelope,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  fakeVoice,
  managedRow,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { ChatPanel } from '../ChatPanel';
import { PAUSE_MS } from './useListening';

beforeEach(() => {
  localStorage.clear();
  vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

const at = '2026-11-15T12:00:00.000Z';
const said = (from: ChatMessage['from'], text: string): ChatMessage => ({
  id: text,
  at,
  text,
  from,
});
const scout = managedRow('dddddddd', {
  view: 'structured',
  bot: 'scout',
  home: true,
  lastState: { state: 'idle', confidence: 1, at, source: 'hook' },
});
const permission: PendingPrompt = {
  status: 'pending',
  session: 'dddddddd',
  id: 'p1',
  kind: 'permission',
  tool: 'Bash',
  summary: 'rm old-chart.png',
  options: [{ id: 'allow', label: 'Allow' }],
  freeText: false,
};
const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const bar = () => named('Hands-free')?.textContent ?? '';
const box = () => document.querySelector<HTMLTextAreaElement>('[data-session-input]')?.value;

async function open(row: TreeRow = scout, refuse?: string) {
  const voice = fakeVoice({ refuse });
  const follows = fakeFollows();
  const sent: string[] = [];
  let setRow: (row: TreeRow) => void = () => {};
  function Screen() {
    const [shown, show] = useState(row);
    setRow = show;
    return (
      <ChatPanel
        sessionId={row.id}
        row={shown}
        acting={false}
        onSend={(text, form) => {
          sent.push(text);
          form.reset();
        }}
      />
    );
  }
  const { bridge, calls } = fakeBridge({
    'sessions controls': () =>
      envelope({ session: row.id, agent: 'claude', models: [], efforts: [], modes: [] }),
  });
  await renderWithMesa(
    <Screen />,
    bridge,
    fakePlatform({ follow: follows.host, voice: voice.host }),
  );
  await act(async () =>
    follows.push({
      type: 'chat',
      messages: [said('you', 'Morning'), said('agent', 'The tide is **low**.')],
      count: 2,
      more: false,
    }),
  );
  const state = (next: 'working' | 'idle') =>
    act(async () => setRow({ ...row, lastState: { ...row.lastState, state: next } } as TreeRow));
  return {
    voice,
    sent,
    calls,
    prompt: (prompt: PendingPrompt | null) =>
      act(async () => follows.push({ type: 'prompt', prompt })),
    wait: (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms))),
    hear: async (text: string) => {
      await act(async () => voice.hear(text));
      await act(async () => void (await vi.advanceTimersByTimeAsync(PAUSE_MS + 50)));
    },
    /** A whole turn that ends with `text`. */
    reply: async (text: string) => {
      await state('working');
      await act(async () => follows.push({ type: 'item', item: said('agent', text) }));
      await state('idle');
    },
    state,
    show: (next: TreeRow) => act(async () => setRow(next)),
  };
}

/** Picks `name` in the message box's tools. */
async function choose(name: string) {
  await press(named('More tools'), 'Enter');
  const item = [...document.querySelectorAll<HTMLElement>('[role="menuitemcheckbox"]')].find(
    (each) => each.textContent?.includes(name),
  );
  await click(item);
}

test('nothing is heard or read until it is turned on, and only in a bot chat', async () => {
  const { voice, reply } = await open();
  await reply('New tide');
  expect(voice.calls).toEqual([]);
  expect(voice.said).toEqual([]);
  const plain = await open(managedRow('eeeeeeee', { view: 'structured' }));
  expect(named('Read aloud')).toBeUndefined();
  await press(named('More tools'), 'Enter');
  expect(document.body.textContent).not.toContain('Hands-free');
  expect(plain.voice.calls).toEqual([]);
});

test('Read aloud reads one reply, and a click or Escape stops it', async () => {
  const { voice } = await open();
  await click(named('Read aloud'));
  expect(voice.said).toEqual([['The tide is low.']]);
  await click(named('Stop reading'));
  expect(voice.speaking()).toBe(false);
  await click(named('Read aloud'));
  await press(document.body, 'Escape');
  expect(voice.speaking()).toBe(false);
  expect(named('Stop reading')).toBeUndefined();
  expect(voice.calls).toEqual(['silence', 'silence']);
});

test('Speak replies reads each new reply of its chat, and is kept until turned off', async () => {
  const { voice, reply } = await open();
  await choose('Speak replies');
  expect(voice.said).toEqual([]);
  await reply('New tide');
  expect(voice.said).toEqual([['New tide']]);
  expect(voice.calls).not.toContain('listen');
  await open({ ...scout, id: 'ffffffff' } as TreeRow);
  expect(named('Stop speaking replies')).toBeUndefined();
  const again = await open();
  await click(named('Stop speaking replies'));
  await again.reply('Newer tide');
  expect(again.voice.said).toEqual([]);
});

test('hands-free listens, sends after a pause, reads the reply with the microphone off, and listens again', async () => {
  const { voice, sent, hear, reply, calls } = await open();
  const before = calls.length;
  await choose('Hands-free');
  expect(voice.listening()).toBe(true);
  expect(bar()).toContain('Listening');
  await act(async () => voice.hear('What is'));
  expect(bar()).toContain('What is');
  expect(sent).toEqual([]);
  await hear('What is the wind doing');
  expect(sent).toEqual(['What is the wind doing']);
  expect(voice.listening()).toBe(false);
  await reply('It blows.');
  expect(voice.said).toEqual([['It blows.']]);
  expect(voice.listening()).toBe(false);
  expect(bar()).toContain('Microphone off');
  await act(async () => voice.finish());
  expect(voice.listening()).toBe(true);
  await press(document.body, 'Escape');
  expect(voice.listening()).toBe(false);
  expect(bar()).toBe('');
  // What was heard went nowhere but to the message that was sent.
  expect(JSON.stringify(calls.slice(before))).not.toContain('wind');
});

test('a prompt of the agent is never answered by voice', async () => {
  const { voice, sent, hear, prompt } = await open();
  await choose('Hands-free');
  await act(async () => voice.hear('Yes, allow'));
  await prompt(permission);
  expect(voice.listening()).toBe(false);
  await hear('Yes, allow it');
  expect(sent).toEqual([]);
  expect(bar()).toContain('Answer above with a click');
  await prompt(null);
  expect(voice.listening()).toBe(true);
});

test('what may be a yes to a question waits for a click', async () => {
  const { voice, sent, hear, reply } = await open();
  await choose('Hands-free');
  await reply('Shall I delete the old chart?');
  await act(async () => voice.finish());
  await hear('Yes go ahead and delete all of it');
  expect(sent).toEqual([]);
  expect(box()).toBe('Yes go ahead and delete all of it');
  expect(bar()).toContain('Press Send');
  expect(voice.listening()).toBe(false);
  await click(named('Send'));
  expect(sent).toEqual(['Yes go ahead and delete all of it']);
});

test('a yes waits for a click after a reply that asks with no question mark', async () => {
  const { sent, hear, reply, voice } = await open();
  await choose('Hands-free');
  await reply('Say yes and I will delete the old chart.');
  await act(async () => voice.finish());
  await hear('Yes');
  expect(sent).toEqual([]);
  expect(box()).toBe('Yes');
});

test('hands-free ends when its session does', async () => {
  const { voice, show } = await open();
  await choose('Hands-free');
  expect(voice.listening()).toBe(true);
  await show({ ...scout, endedAt: at } as TreeRow);
  expect(voice.listening()).toBe(false);
  await show(scout);
  expect(voice.listening()).toBe(false);
  expect(bar()).toBe('');
});

test('a hidden window and a locked Mac end it, and a refused microphone says why', async () => {
  const { voice } = await open();
  await choose('Hands-free');
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
  await act(async () => void document.dispatchEvent(new Event('visibilitychange')));
  hidden.mockRestore();
  expect(voice.listening()).toBe(false);
  expect(bar()).toBe('');
  await choose('Hands-free');
  expect(voice.listening()).toBe(true);
  await act(async () => voice.lock());
  expect(voice.listening()).toBe(false);
  expect(bar()).toBe('');
  await open(scout, 'Mesa may not use Microphone.');
  await choose('Hands-free');
  expect(document.body.textContent).toContain('Mesa may not use Microphone.');
  expect(bar()).toBe('');
});

test('a silence listens again, and a microphone that keeps failing ends it', async () => {
  const { voice, wait } = await open();
  await choose('Hands-free');
  await wait(10_000);
  await act(async () => voice.fail('No speech detected'));
  expect(voice.listening()).toBe(true);
  for (let n = 0; n < 3; n += 1) await act(async () => voice.fail('No input'));
  expect(voice.listening()).toBe(false);
  expect(document.body.textContent).toContain('No input');
});
