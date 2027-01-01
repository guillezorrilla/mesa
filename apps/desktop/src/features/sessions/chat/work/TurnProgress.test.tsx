// @vitest-environment happy-dom
import type { ChatItem } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  envelope,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
import { ChatPanel } from '../ChatPanel';

test('a working turn counts its seconds after the newest step, and a command says what it is for', async () => {
  const at = '2026-01-01T10:00:00.000Z';
  const messages: ChatItem[] = [
    { id: 'q', from: 'you', at, text: 'Check the pier', turnStartedAt: at },
    {
      id: 'steps:c',
      from: 'steps',
      at,
      text: 'Ran 1 command',
      steps: [
        {
          id: 'c',
          kind: 'command',
          line: 'Bash ls pier',
          target: 'ls pier',
          purpose: 'List the pier',
          status: 'done',
          visible: true,
        },
      ],
    },
    // Sent while the turn runs, which goes on with it.
    { id: 'm', from: 'you', at: '2026-01-01T10:00:03.000Z', text: 'And the lamp' },
    { id: 'a', from: 'agent', at, text: 'The pier is clear so far.' },
  ];
  const panel = async (state: 'working' | 'idle') => {
    const follows = fakeFollows();
    const { bridge } = fakeBridge({
      'sessions controls': () =>
        envelope({ session: 'dddddddd', agent: 'claude', models: [], efforts: [], modes: [] }),
    });
    const row = managedRow('dddddddd', { view: 'structured' });
    row.lastState = { ...row.lastState, state };
    await renderWithMesa(
      <ChatPanel sessionId="dddddddd" row={row} acting={false} onSend={() => {}} />,
      bridge,
      fakePlatform({ follow: follows.host }),
    );
    await act(async () => follows.push({ type: 'chat', messages, count: 4, more: false }));
  };
  const progress = () => document.querySelector('[data-testid="turn-progress"]');
  vi.useFakeTimers();
  try {
    vi.setSystemTime(Date.parse(at) + 4000);
    await panel('idle');
    expect(progress()).toBeNull();
    document.body.replaceChildren();
    await panel('working');
    expect(document.querySelector('[data-step-id="c"]')?.textContent).toContain('List the pier');
    expect(progress()?.textContent).toContain('4s');
    await act(async () => vi.advanceTimersByTime(1000));
    expect(progress()?.textContent).toContain('5s');
  } finally {
    vi.useRealTimers();
  }
});
