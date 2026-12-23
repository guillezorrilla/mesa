// @vitest-environment happy-dom
import type { ChatActivity, SessionChat } from '@mesa/core';
import { expect, test, vi } from 'vitest';
import { ChatPanel } from '@/features/sessions/chat/ChatPanel';
import { click, envelope, fakeBridge, managedRow, renderWithMesa } from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import { OpenItemContext } from './openItem';

const at = (minute: number) => new Date(Date.UTC(2026, 11, 15, 9, minute)).toISOString();
const item = { id: 't-41', number: 41, title: 'Pay button' };
const activity: ChatActivity[] = [
  { id: '41:0', at: at(1), kind: 'added', to: 'running', item },
  { id: '41:1', at: at(2), kind: 'started', worker: 'bbbbbbbb', workerName: 'Fix the tap', item },
  { id: 'run:r1', at: at(10), kind: 'run', source: 'Scheduled', rule: 'Morning digest' },
];
const chat: SessionChat = {
  messages: [
    { id: 'm1', at: at(0), from: 'you', text: 'Track the pay button' },
    { id: 'm2', at: at(3), from: 'agent', text: 'On it' },
    { id: 'm3', at: at(10), from: 'you', text: 'Write the digest' },
    { id: 'm4', at: at(11), from: 'agent', text: 'Two items moved' },
  ],
  count: 4,
  more: false,
  activity,
};
const home = managedRow('aaaaaaaa', { bot: 'scout', home: true });

async function show(run?: { id: string; name: string; note?: string }) {
  const openItem = vi.fn();
  const navigate = vi.fn();
  const { bridge } = fakeBridge({ chat: () => envelope(chat) });
  const byTestId = await renderWithMesa(
    <NavigateContext value={navigate}>
      <OpenItemContext value={openItem}>
        <ChatPanel sessionId="aaaaaaaa" row={home} run={run} acting={false} onSend={() => {}} />
      </OpenItemContext>
    </NavigateContext>,
    bridge,
  );
  const chip = (text: string) =>
    [...document.querySelectorAll('button')].find((b) => b.textContent === text);
  return { byTestId, openItem, navigate, chip };
}

test("a bot's chat has what happened to its items between its messages, each chip opening its own", async () => {
  const { byTestId, openItem, navigate, chip } = await show();
  expect(byTestId('chat-activity').map((row) => row.textContent)).toEqual([
    'AddedPay buttonto In progress',
    'StartedFix the tap',
  ]);
  const text = document.body.textContent ?? '';
  expect(text.indexOf('Started')).toBeLessThan(text.indexOf('On it'));
  await click(chip('Pay button'));
  expect(openItem).toHaveBeenCalledWith('t-41');
  await click(chip('Fix the tap'));
  expect(navigate).toHaveBeenCalledWith({ kind: 'session', id: 'bbbbbbbb' });
  expect(byTestId('chat-run')[0]?.textContent).toContain('Scheduled · Morning digest · ');
});

test('a run alone is its header and what followed; one that is not in the chat says so', async () => {
  await show({ id: 'r1', name: 'Morning digest' });
  expect(document.body.textContent).toContain('Two items moved');
  expect(document.body.textContent).not.toContain('On it');
  document.body.innerHTML = '';
  await show({ id: 'gone', name: 'Morning digest', note: 'Skipped: paused' });
  expect(document.body.textContent).toContain(
    'Morning digest is not in this chat: Skipped: paused',
  );
});
