// @vitest-environment happy-dom
import type { ChatItem, ChatMessage, ChatRun, SessionChat, SharedConversation } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { type Bots, BotsContext } from '@/features/bots/useBots';
import {
  asking,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  managedRow,
  press,
  renderWithMesa,
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { ChatPanel } from './ChatPanel';
import { transcriptHolds } from './useChat';

beforeEach(() => localStorage.clear());

const at = '2026-09-28T12:00:00.000Z';
const said = (from: ChatMessage['from'], text: string, id = text): ChatMessage => ({
  id,
  at,
  text,
  from,
});
const chatOf = (messages: ChatItem[], more = false): SessionChat => ({
  messages,
  count: messages.length,
  more,
});

test('chat shows the prompts as plain bubbles and the replies as Markdown, oldest first', async () => {
  const { bridge, calls } = fakeBridge({
    chat: () =>
      envelope(
        chatOf([
          said('you', 'Find the **heron**'),
          said('agent', 'Found it in:\n\n```\nheron.txt\n```'),
        ]),
      ),
  });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />,
    bridge,
  );
  expect(calls).toContainEqual(['--json', 'chat', '--count', '20', '--', 'a1b2c3d4']);
  const list = byTestId('chat-messages')[0];
  // Each message's time shows on hover.
  expect([...(list?.querySelectorAll('time') ?? [])].map((time) => time.dateTime)).toEqual([
    at,
    at,
  ]);
  for (const time of list?.querySelectorAll('time') ?? []) time.remove();
  const rows = [...(list?.querySelectorAll('li') ?? [])].map((row) =>
    row.textContent?.replace(/\s+/g, ' ').trim(),
  );
  expect(rows).toEqual(['Find the **heron**', 'Found it in: heron.txt']);
  expect(list?.querySelector('pre')?.textContent).toBe('heron.txt');
  expect(list?.querySelector('[aria-label="Copy code"]')).not.toBeNull();
});

test('a running session with no transcript yet asks for the first message, an ended one says why', async () => {
  const none = { ...chatOf([]), unavailable: 'Native transcript is not available' };
  const { bridge } = fakeBridge({ chat: () => envelope(none) });
  const lastState = { confidence: 1, at, source: 'hook' } as const;
  const says = async (state: 'idle' | 'stopped') => {
    const row = managedRow('a1b2c3d4', { lastState: { ...lastState, state } });
    const panel = <ChatPanel sessionId="a1b2c3d4" row={row} acting={false} onSend={() => {}} />;
    return (await renderWithMesa(panel, bridge))('chat-messages')[0]?.textContent;
  };
  expect(await says('idle')).toBe('No messages yet. Write the first one below.');
  expect(await says('stopped')).toBe('Native transcript is not available');
});

test('a chat that goes on from a share has the shared conversation above its own messages', async () => {
  const shared: SharedConversation = {
    title: 'Light the cove',
    project: 'harbor',
    agent: 'claude',
    model: null,
    turns: 1,
    older: false,
    startedAt: at,
    files: [{ path: 'lamp.txt', added: 2, removed: 1, leftOut: false }],
    patch: true,
    added: 2,
    removed: 1,
    applied: true,
    messages: [
      { from: 'you', at, text: 'Light the lamp' },
      {
        from: 'steps',
        at,
        text: 'Edited 1 file',
        steps: [{ line: 'Edit lamp.txt', status: 'done' }],
      },
      { from: 'agent', at, text: 'Lit. ![map](https://tide.test/x.png) <b>now</b>' },
    ],
  };
  const { bridge, calls } = fakeBridge({
    chat: () => envelope(chatOf([said('you', 'And the pier?')])),
    'share show': () => envelope(shared),
  });
  const row = managedRow('a1b2c3d4', { shareFiles: 'a1b2c3d4' } as never);
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" row={row} acting={false} onSend={() => {}} />,
    bridge,
  );
  expect(calls).toContainEqual(['--json', 'share', 'show', '--', 'a1b2c3d4']);
  const text = byTestId('chat-messages')[0]?.textContent ?? '';
  const order = [
    'Light the cove',
    'Light the lamp',
    'Lit.',
    'already in this branch',
    'You continue from here',
    'And the pier?',
  ];
  const places = order.map((part) => text.indexOf(part));
  expect(places).not.toContain(-1);
  expect(places).toEqual([...places].sort((a, b) => a - b));
  expect(document.querySelector('[data-testid="chat-messages"] img')).toBeNull();
  expect(document.querySelector('[data-testid="chat-messages"] b')).toBeNull();
});

test('Enter sends what is typed, Shift+Enter does not', async () => {
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf([])) });
  const onSend = vi.fn();
  await renderWithMesa(<ChatPanel sessionId="a1b2c3d4" acting={false} onSend={onSend} />, bridge);
  const field = document.querySelector<HTMLTextAreaElement>('[aria-label="Message a1b2c3d4"]');
  if (!field) throw new Error('no composer');
  await fill(field, 'Chart the tide');
  await press(field, 'Enter', { shiftKey: true });
  expect(onSend).not.toHaveBeenCalled();
  await press(field, 'Enter');
  expect(onSend).toHaveBeenCalledWith('Chart the tide', field.form, undefined);
});

test('a sent prompt shows as Sending until the transcript holds it', async () => {
  let messages = [said('agent', 'Ready.')];
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf(messages)) });
  const sent = { id: 'a1b2c3d4', prompt: 'Chart the tide', at: Date.parse(at) };
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} sent={sent} onSend={() => {}} />,
    bridge,
  );
  expect(byTestId('chat-messages')[0]?.textContent).toContain('Chart the tideSending');
  messages = [...messages, said('you', 'Chart the tide')];
  await new Promise((done) => setTimeout(done, 2500));
  expect(byTestId('chat-messages')[0]?.textContent).not.toContain('Sending');
});

test('a command sent shows as Running, and a prompt sent mid-turn as Queued', async () => {
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf([said('agent', 'Ready.')])) });
  const run = { id: 'a1b2c3d4', prompt: '/usage', at: Date.parse(at) };
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} sent={run} onSend={() => {}} />,
    bridge,
  );
  expect(byTestId('chat-messages')[0]?.textContent).toContain('/usageRunning');
  const working = managedRow('a1b2c3d4', {
    lastState: { state: 'working', confidence: 1, at, source: 'hook' },
  });
  const queued = { ...run, prompt: 'Chart the tide' };
  const again = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" row={working} acting={false} sent={queued} onSend={() => {}} />,
    bridge,
  );
  expect(again('chat-messages')[0]?.textContent).toContain('Chart the tideQueued');
});

test('Older messages reads further back', async () => {
  const { bridge, calls } = fakeBridge({
    chat: (args) => envelope(chatOf([said('agent', `count ${args.at(-3)}`)], args.at(-3) === '20')),
  });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />,
    bridge,
  );
  const older = [...document.querySelectorAll('button')].find(
    (button) => button.textContent === 'Older messages',
  );
  await click(older);
  expect(calls).toContainEqual(['--json', 'chat', '--count', '40', '--', 'a1b2c3d4']);
  expect(byTestId('chat-messages')[0]?.textContent).toContain('count 40');
});

test('a transcript holds a sent prompt once one of the person since says it', () => {
  const sent = { id: 'a1b2c3d4', prompt: ' Chart the tide ', at: Date.parse(at) };
  expect(transcriptHolds([said('agent', 'Chart the tide')], sent)).toBe(false);
  expect(transcriptHolds([{ ...said('you', 'Chart the tide'), at: null }], sent)).toBe(true);
  expect(transcriptHolds([said('you', 'Chart the tide')], sent)).toBe(true);
  const earlier = { ...said('you', 'Chart the tide'), at: '2026-09-28T11:00:00.000Z' };
  expect(transcriptHolds([earlier], sent)).toBe(false);
});

test("a guardrail's block shows beside the composer", async () => {
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf([])) });
  await renderWithMesa(
    <ChatPanel
      sessionId="a1b2c3d4"
      acting={false}
      refused="Not sent to a1b2c3d4: the text holds a destructive command (rm -rf)"
      onSend={() => {}}
    />,
    bridge,
  );
  expect(document.querySelector('[role="alert"]')?.textContent).toContain('destructive command');
});

test('typing /us in the composer offers /usage and Tab completes it', async () => {
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([])),
    commands: () =>
      envelope([
        { name: 'usage', description: 'Show plan usage', source: 'builtin' },
        { name: 'model', description: 'Choose the model', source: 'builtin' },
      ]),
  });
  await renderWithMesa(<ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />, bridge);
  const field = document.querySelector<HTMLTextAreaElement>('[aria-label="Message a1b2c3d4"]');
  if (!field) throw new Error('no composer');
  const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set;
  await act(async () => {
    set?.call(field, '/us');
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => new Promise((r) => setTimeout(r, 0)));
  expect(document.querySelector('[aria-label="Slash commands"]')?.textContent).toContain('/usage');
  expect(document.querySelector('[aria-label="Slash commands"]')?.textContent).not.toContain(
    '/model',
  );
  await press(field, 'Tab');
  expect(field.value).toBe('/usage');
});

test('a run of steps shows as one collapsed row that opens to its steps in order', async () => {
  const run: ChatMessage | ChatRun = {
    id: 'steps:s1',
    at,
    from: 'steps',
    text: 'Read 2 files, ran 1 command',
    steps: [
      { id: 's1', line: 'Read a.ts', status: 'done' },
      { id: 's2', line: 'Read b.ts', status: 'done' },
      { id: 's3', line: 'Bash ls', status: 'done' },
    ],
  };
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([said('you', 'Look'), run, said('agent', 'Done.')])),
  });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />,
    bridge,
  );
  const details = byTestId('chat-messages')[0]?.querySelector('details');
  expect(details?.open).toBe(false);
  expect(details?.querySelector('summary')?.textContent).toBe('Read 2 files, ran 1 command');
  expect([...(details?.querySelectorAll('ol li') ?? [])].map((li) => li.textContent)).toEqual([
    'Read a.ts',
    'Read b.ts',
    'Bash ls',
  ]);
});

test('a session waiting on a permission shows its answer card and the composer says Answer above', async () => {
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([])),
    prompt: () =>
      envelope({
        status: 'pending',
        session: 'a1b2c3d4',
        id: 'p1',
        kind: 'permission',
        tool: 'Bash',
        summary: 'touch beacon.txt',
        options: [{ id: 'allow', label: 'Allow' }],
        freeText: false,
      }),
  });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" row={asking} acting={false} onSend={() => {}} />,
    bridge,
  );
  expect(byTestId('session-prompt')[0]?.textContent).toContain('Allow Bash?');
  const field = document.querySelector<HTMLTextAreaElement>('[aria-label="Message a1b2c3d4"]');
  expect(field?.disabled).toBe(true);
  expect(field?.placeholder).toBe('Answer above');
});

test("a reply's table renders as a table that scrolls sideways on its own", async () => {
  const table = '| Port | Tide |\n| --- | --- |\n| Lisbon | 06:12 |';
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf([said('agent', table)])) });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />,
    bridge,
  );
  const cells = byTestId('chat-messages')[0]?.querySelectorAll('td');
  expect([...(cells ?? [])].map((cell) => cell.textContent)).toEqual(['Lisbon', '06:12']);
  expect(byTestId('chat-messages')[0]?.querySelector('table')?.parentElement?.className).toContain(
    'overflow-x-auto',
  );
});

test('a turn that edited files closes with their card, and See all opens the diff', async () => {
  const run: ChatRun = {
    id: 'steps:e1',
    at,
    from: 'steps',
    text: 'Edited 2 files',
    steps: [],
    edits: [
      { path: '/work/harbour/src/tides.ts', added: 5, removed: 1 },
      { path: '/work/harbour/src/moon.ts', added: 1, removed: 2 },
    ],
  };
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([said('you', 'Fix it'), run, said('agent', 'Fixed.')])),
  });
  const onOpenDiff = vi.fn();
  await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} onOpenDiff={onOpenDiff} />,
    bridge,
  );
  const card = document.querySelector('[aria-label="Edited 2 files"]');
  expect(card?.textContent).toContain('tides.tsharbour/src+5 -1');
  expect(card?.textContent).toContain('+6 -3');
  await click(
    [...(card?.querySelectorAll('button') ?? [])].find((b) => b.textContent === 'See all'),
  );
  expect(onOpenDiff).toHaveBeenCalled();
});

test('a bot chat folds its brief, names the bot, and shows what waits for Resume', async () => {
  const brief = '[mesa] You are scout, a bot: a named agent.\nRead AGENTS.md.';
  const bot = testBot('scout', { paused: { at } });
  const waiting = [
    { kind: 'message' as const, text: 'Check the tides', from: 'person', since: at },
    { kind: 'run' as const, text: '', from: 'morning-digest', since: at },
  ];
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([said('you', brief), said('agent', 'Hello')])),
    'bots show': () => envelope(testBotDetail(bot, { waiting })),
  });
  const home = managedRow('a1b2c3d4', { bot: 'scout', home: true });
  const bots = { ofSession: () => bot, sessions: [home] } as unknown as Bots;
  const byTestId = await renderWithMesa(
    <BotsContext value={bots}>
      <ChatPanel sessionId="a1b2c3d4" row={home} acting={false} onSend={() => {}} />
    </BotsContext>,
    bridge,
  );
  const list = byTestId('chat-messages')[0];
  expect(list?.textContent).not.toContain('Read AGENTS.md.');
  await click(list?.querySelector('button[aria-expanded]') ?? undefined);
  expect(list?.textContent).toContain('Read AGENTS.md.');
  expect(byTestId('held-message').map((row) => row.textContent)).toEqual([
    'Check the tidesWaits for Resume',
  ]);
  expect(document.querySelector('textarea')?.placeholder).toContain('Message Scout');
});

test('a Code Mode chat lists each script and what it did, and Stop interrupts its terminal', async () => {
  const run: ChatRun = {
    id: 'steps:s',
    at,
    text: 'Ran 1 command, edited 1 file',
    from: 'steps',
    steps: [
      { id: 's', status: 'done', line: 'Add a lantern to the notes', script: true },
      { id: 'b', status: 'done', line: 'Bash ls' },
      { id: 'e', status: 'done', line: 'Edited notes.txt +1 -0' },
    ],
    edits: [{ path: 'notes.txt', added: 1, removed: 0 }],
  };
  const { bridge, calls } = fakeBridge({
    chat: () => envelope(chatOf([said('you', 'Add a lantern'), run])),
    interrupt: () => envelope({ session: 'a1b2c3d4', interrupted: true, receipt: null }),
  });
  const row = managedRow('a1b2c3d4', { chat: 'transcript' });
  const byTestId = await renderWithMesa(
    <ChatPanel sessionId="a1b2c3d4" row={row} acting={false} onSend={() => {}} />,
    bridge,
  );
  const steps = [...(byTestId('chat-messages')[0]?.querySelectorAll('details li') ?? [])];
  expect(steps.map((step) => step.textContent)).toEqual(run.steps.map((step) => step.line));
  expect(byTestId('chat-messages')[0]?.textContent).toContain('notes.txt');
  await click(document.querySelector<HTMLButtonElement>('button[aria-label^="Stop"]') ?? undefined);
  expect(calls).toContainEqual(['--json', 'interrupt', '--', 'a1b2c3d4']);
});

test('a prompt the chat cannot answer offers the terminal', async () => {
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([])),
    prompt: () => envelope({ status: 'unsupported', session: 'a1b2c3d4', reason: 'In the pane' }),
  });
  const row = managedRow('a1b2c3d4', {
    chat: 'transcript',
    lastState: { state: 'waiting-question', confidence: 0.95, at, source: 'hook' },
  });
  const onTerminal = vi.fn();
  const byTestId = await renderWithMesa(
    <ChatPanel
      sessionId="a1b2c3d4"
      row={row}
      acting={false}
      onSend={() => {}}
      onTerminal={onTerminal}
    />,
    bridge,
  );
  await click(byTestId('session-prompt')[0]?.querySelector('button') ?? undefined);
  expect(onTerminal).toHaveBeenCalled();
});

test('the composer offers an image only where the agent takes one, and says when Antigravity queues', async () => {
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([])),
    'sessions controls': () => failure('no host'),
  });
  const working = { state: 'working', confidence: 1, at, source: 'hook' } as const;
  const shows = async (fields: object) => {
    const row = managedRow('a1b2c3d4', { lastState: working, ...fields });
    await renderWithMesa(
      <ChatPanel
        sessionId="a1b2c3d4"
        row={row}
        acting={false}
        onSend={() => {}}
        onPickImage={() => {}}
      />,
      bridge,
    );
    return {
      image: document.querySelector('[aria-label="Attach image"]') !== null,
      queues: document.body.textContent?.includes('once this turn ends'),
    };
  };
  expect(await shows({ agent: 'claude' })).toEqual({ image: true, queues: false });
  expect(await shows({ agent: 'codex' })).toEqual({ image: false, queues: false });
  expect(await shows({ agent: 'antigravity', view: 'structured' })).toEqual({
    image: true,
    queues: true,
  });
});

test('a command its agent answers with a reply says nothing of missing output', async () => {
  const command = { ...said('agent', '/usage'), from: 'command' } as ChatItem;
  const text = async (...messages: ChatItem[]) => {
    const { bridge } = fakeBridge({ chat: () => envelope(chatOf(messages)) });
    const panel = <ChatPanel sessionId="a1b2c3d4" acting={false} onSend={() => {}} />;
    return (await renderWithMesa(panel, bridge))('command-output')[0]?.textContent;
  };
  expect(await text(command, said('agent', 'Weekly limit: 38%'))).toBe('/usage');
  expect(await text(command)).toBe('/usageNo output');
});
