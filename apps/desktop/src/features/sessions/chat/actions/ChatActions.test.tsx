// @vitest-environment happy-dom
import type { ChatItem, ChatQueued, SessionChat } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  fill,
  managedRow,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { useSessionPrompt } from '../../selected/prompt/useSessionPrompt';
import { ChatPanel } from '../ChatPanel';
import { transcriptHolds } from '../useChat';

test('chat_queue_and_fork keeps the right draft, delivery and actions through reconnects', async () => {
  localStorage.clear();
  const session = 'a1b2c3d4';
  const at = '2026-01-01T00:00:00.000Z';
  const messages: ChatItem[] = [
    { id: 'brief', from: 'you', text: '[mesa] You are Scout, a bot: read the chart', at },
    { id: 'a', from: 'you', text: 'Chart the tide', at, sendId: 'previous' },
    {
      id: 'reply',
      turnId: 'a',
      from: 'agent',
      text: '**Lamp** lit',
      at,
      forkPoint: 't1',
      footer: { model: 'tern', elapsedMs: 1234, usage: { outputTokens: 32 } },
    },
    { id: 'b', from: 'you', text: 'Chart the tide', at },
  ];
  expect(
    transcriptHolds(messages, { id: session, prompt: 'Chart the tide', at: 0, sendId: 'other' }),
  ).toBe(false);
  const select = vi.fn();
  const requests: ChatQueued[] = [];
  let queue: ChatQueued[] = [];
  const follow = fakeFollows();
  localStorage.setItem('mesa.chat.fixture.reading', JSON.stringify({ shortcut: 'command' }));
  const { bridge } = fakeBridge({
    profile: () => envelope({ profile: 'fixture', dir: '/fixture' }),
    'sessions controls': () =>
      envelope({ session, agent: 'codex', models: [], efforts: [], modes: [] }),
    'bots show': () => envelope({ waiting: [] }),
    'chat --action': (_, stdin) => {
      const request = JSON.parse(stdin ?? '{}');
      if (request.action === 'fork') {
        expect(request.id).toBe('reply');
        return envelope({ id: 'b2c3d4e5' });
      }
      if (request.action === 'attach')
        return envelope({
          name: request.name,
          session,
          profile: 'fixture',
          path: `/fixture/${request.name}`,
          revision: 'rev',
        });
      requests.push(request);
      if (request.action === 'steer') return failure('The turn ended', 'not_found');
      if (request.action === 'queue') queue = [...queue, request];
      if (request.action === 'edit') queue = queue.map((m) => (m.id === request.id ? request : m));
      if (request.action === 'cancel') queue = queue.filter((m) => m.id !== request.id);
      follow.push({ type: 'queue', queue });
      return envelope({ id: request.id, queue });
    },
  });
  function Home({ id }: { id: string }) {
    const prompt = useSessionPrompt({
      act: async (action) => void (await action()),
      selectedSession: id,
      selectionVersion: { current: 0 },
      openDialog: () => {},
      closeDialog: () => {},
    });
    const row = managedRow(id, {
      agent: 'codex',
      agentSessionId: 'native',
      view: 'structured',
      home: true,
      bot: 'scout',
      lastState: { state: 'working', confidence: 1, source: 'hook', at },
    });
    return (
      <ChatPanel
        sessionId={id}
        row={row}
        onForked={select}
        acting={false}
        sent={prompt.sent}
        refused={prompt.refused?.text}
        onSend={(text, form, image, submission) =>
          void prompt.send(id, text, form, false, image, submission)
        }
      />
    );
  }
  const mount = async (id = session, delivery: SessionChat['delivery'] = 'steer') => {
    await renderWithMesa(<Home id={id} />, bridge, fakePlatform({ follow: follow.host }));
    await act(async () =>
      follow.push({
        type: 'chat',
        messages,
        profile: 'fixture',
        delivery,
        count: messages.length,
        more: false,
        queue: id === session ? queue : [],
      }),
    );
  };
  const find = (name: string, host: ParentNode = document) =>
    host.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`) ?? undefined;
  const label = (text: string) =>
    [...document.querySelectorAll('button')].find((b) => b.textContent === text);
  const field = () => document.querySelector<HTMLTextAreaElement>('textarea[data-session-input]');
  await mount();
  await press(field(), 'ArrowUp');
  expect(field()?.value).toBe('Chart the tide');
  await press(field(), 'ArrowDown');
  expect(field()?.value).toBe('');
  await fill(field(), 'foredeck');
  await press(field(), 's', { metaKey: true });
  expect(field()?.value).toBe('');
  for (const text of ['one', 'two']) {
    await fill(field(), text);
    await click(label('Queue'));
  }
  expect(queue.map((m) => m.text)).toEqual(['one', 'two']);
  await click(find('Edit queued message'));
  const queued = document.querySelector<HTMLTextAreaElement>('[aria-label="Queued prompt"]');
  await fill(queued, 'changed');
  await press(queued, 'Enter');
  expect(queue.map((m) => m.text)).toEqual(['one', 'two']);
  await press(queued, 'Enter', { metaKey: true });
  localStorage.removeItem('mesa.chat.fixture.reading');
  expect(queue.map((m) => m.text)).toEqual(['changed', 'two']);
  await click(find('Discard saved draft'));
  await click(label('Undo'));
  await click(find('Restore stash'));
  expect(field()?.value).toBe('foredeck');
  const data = new DataTransfer();
  data.items.add(new File(['png'], 'lamp.png', { type: 'image/png' }));
  await act(async () => {
    field()?.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, clipboardData: data }));
    await new Promise((resolve) => setTimeout(resolve, 20));
  });
  expect(find('Remove lamp.png')).toBeTruthy();
  await mount('b2c3d4e5', 'next');
  expect(field()?.value).toBe('');
  await fill(field(), 'other');
  expect(find('Queue')).toBeTruthy();
  expect(document.querySelector('[aria-label="Queued messages"]')).toBeNull();
  await mount();
  expect(field()?.value).toBe('foredeck');
  expect(document.body.textContent).toContain('changed');
  await click(
    document.querySelectorAll<HTMLButtonElement>('[aria-label="Cancel queued message"]')[1],
  );
  expect(queue.map((m) => m.text)).toEqual(['changed']);
  await press(field(), 'Enter');
  expect(document.body.textContent).toContain('The turn ended');
  expect(field()?.value).toBe('foredeck');
  expect(find('Remove lamp.png')).toBeTruthy();
  expect(requests.at(-1)?.files[0]?.name).toBe('lamp.png');
  const reply = document.querySelector<HTMLElement>('[data-chat-message="reply"]');
  if (!reply) throw Error('missing reply');
  const stats = reply.querySelector('[data-turn-stats]');
  expect(stats?.textContent).toContain('tern');
  expect(stats?.textContent).toContain('1.2s');
  expect(stats?.querySelector('summary')?.textContent).toBe('32 output tokens');
  expect(stats?.querySelector('li')?.textContent).toBe('32 output');
  await click(find('Raw Markdown', reply));
  expect(reply.querySelector('pre')?.textContent).toBe('**Lamp** lit');
  await click(find('Show formatted message', reply));
  await click(find('Pin message', reply));
  await click(find('Quote message', reply));
  expect(find('Jump to quoted message')).toBeTruthy();
  await click(find('Jump to quoted message'));
  expect(document.activeElement).toBe(reply);
  await click(find('Fork from here', reply));
  expect(select).toHaveBeenCalledWith('b2c3d4e5');
  expect(find('Edit and resend')).toBeTruthy();
  await mount(session, 'midTurn');
  expect(find('Unpin message')).toBeTruthy();
  expect(find('Send mid-turn')).toBeTruthy();
  expect(find('Jump to quoted message')).toBeTruthy();
  await press(field(), 'Enter');
  const accepted = requests.at(-1);
  expect(accepted?.text).toContain('foredeck');
  expect(field()?.value).toBe('');
  // Reopen after losing the command reply. The queued copy is the acknowledgement.
  await mount(session, 'steer');
  await fill(field(), 'wait for reply');
  await press(field(), 'Enter');
  const lost = requests.at(-1);
  if (!lost) throw Error('no refused prompt');
  expect(field()?.value).toBe('wait for reply');
  queue.push(lost);
  await mount();
  expect(field()?.value).toBe('');
  localStorage.clear();
});

test('chat tools preview a rewrite and let an idle goal run without submitting the draft', async () => {
  localStorage.clear();
  const session = 'aa112233';
  const follow = fakeFollows();
  const send = vi.fn();
  const requests: string[] = [];
  const { bridge } = fakeBridge({
    'sessions controls': () =>
      envelope({ session, agent: 'claude', models: [], effort: 'xhigh', efforts: [], modes: [] }),
    'agents models': () => envelope({}),
    'chat --action': (_, stdin) => {
      const request = JSON.parse(stdin ?? '{}');
      requests.push(request.action);
      if (request.action === 'rewrite') return envelope({ text: 'Check the lamp first.' });
      return envelope({ id: request.id, queue: [] });
    },
  });
  const at = '2026-01-01T00:00:00.000Z';
  const row = managedRow(session, {
    agent: 'claude',
    view: 'structured',
    lastState: { state: 'idle', source: 'hook', confidence: 1, at },
    context: {
      model: 'claude-opus-5-5',
      effort: 'high',
      at,
      source: 'transcript',
      window: 200000,
      used: 13,
    },
  });
  await renderWithMesa(
    <ChatPanel row={row} sessionId={session} acting={false} onSend={send} />,
    bridge,
    fakePlatform({ follow: follow.host }),
  );
  await act(async () =>
    follow.push({
      type: 'chat',
      profile: 'fixture',
      messages: [],
      delivery: 'midTurn',
      queue: [],
      more: false,
      count: 0,
    }),
  );
  const button = (label: string) =>
    document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`) ?? undefined;
  const field = document.querySelector<HTMLTextAreaElement>('[data-session-input]');
  expect(button('Model and effort')?.textContent).toContain('Opus 5.5');
  expect(button('Model and effort')?.textContent).toContain('High');
  await fill(field, 'check lamp');
  await click(button('Optimize prompt'));
  const apply = () =>
    document.querySelector<HTMLButtonElement>('[data-testid=apply-prompt]') ?? undefined;
  await click(apply());
  expect(field?.value).toBe('check lamp');
  await click(apply());
  expect(field?.value).toBe('Check the lamp first.');
  await click(button('Set a goal'));
  await fill(document.querySelector<HTMLTextAreaElement>('#new-bot-goal'), 'Verify the lamp');
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Start goal'));
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 20));
  });
  expect(requests).toEqual(['rewrite', 'remind']);
  expect(send).not.toHaveBeenCalled();
  expect(field?.value).toBe('Check the lamp first.');
});
