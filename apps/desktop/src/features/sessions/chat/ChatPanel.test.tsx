// @vitest-environment happy-dom
import type { ChatItem, ChatMessage, ChatRun, SessionChat, SharedConversation } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import * as markdown from '@/components/text/MarkdownView';
import { homeRows } from '@/features/bots/activity/homeRows';
import { type Bots, BotsContext } from '@/features/bots/useBots';
import {
  asking,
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
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { ChatPanel } from './ChatPanel';
import { turns } from './navigation/history';
import { transcriptHolds } from './useChat';

// KaTeX checks standards mode when MarkdownView imports remark-math, before tests run.
vi.hoisted(() => {
  Object.defineProperty(document, 'compatMode', { value: 'CSS1Compat', configurable: true });
});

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

test('a turn that edited files closes with their card, and See all shows that turn before the checkout', async () => {
  const run: ChatRun = {
    id: 'steps:e1',
    turnId: 'fix',
    at,
    from: 'steps',
    text: 'Edited 2 files',
    steps: [
      {
        id: 'rejected',
        line: 'Edit tides.ts',
        kind: 'edit',
        target: '/work/harbour/src/tides.ts',
        status: 'failed',
        hunk: ['-old', '+rejected'],
      },
      {
        id: 'edit-tides',
        line: 'Edit tides.ts',
        kind: 'edit',
        target: '/work/harbour/src/tides.ts',
        status: 'done',
        hunk: ['-old', '+new'],
      },
    ],
    edits: [
      { path: '/work/harbour/src/tides.ts', added: 5, removed: 1 },
      { path: '/work/harbour/src/moon.ts', added: 1, removed: 2 },
    ],
  };
  const follows = fakeFollows();
  const { bridge } = fakeBridge({
    'sessions controls': () =>
      envelope({ session: 'a1b2c3d4', agent: 'claude', models: [], efforts: [], modes: [] }),
  });
  const onOpenDiff = vi.fn();
  const host = document.createElement('div');
  const open = vi.fn();
  await renderWithMesa(
    <ChatPanel
      sessionId="a1b2c3d4"
      row={managedRow('a1b2c3d4', { view: 'structured' })}
      acting={false}
      onSend={() => {}}
      workspaceTools={{ host, rows: [], open, back: vi.fn(), crew: vi.fn() }}
      onOpenDiff={onOpenDiff}
    />,
    bridge,
    fakePlatform({ follow: follows.host }),
  );
  const items = [said('you', 'Fix it', 'fix'), run];
  await act(async () => follows.push({ type: 'chat', ...chatOf(items) }));
  const card = document.querySelector('[aria-label="Edited 2 files"]');
  expect(card?.textContent).toContain('tides.tsharbour/src+5 -1');
  expect(card?.textContent).toContain('+6 -3');
  expect(card?.querySelectorAll('details')).toHaveLength(1);
  expect(card?.querySelector('details pre')).toBeNull();
  await click(card?.querySelector('summary') ?? undefined);
  expect(card?.querySelector('details pre')?.textContent).toContain('+new');
  expect(card?.textContent).not.toContain('+rejected');
  await act(async () =>
    follows.push({
      type: 'chat',
      ...chatOf([...items, { ...said('agent', 'Fixed.'), turnId: 'fix' }]),
    }),
  );
  const moved = document.querySelector('[aria-label="Edited 2 files"]');
  expect(moved?.querySelector('details pre')?.textContent).toContain('+new');
  await click(
    [...(moved?.querySelectorAll('button') ?? [])].find((b) => b.textContent === 'See all'),
  );
  expect(open).toHaveBeenCalled();
  expect(onOpenDiff).not.toHaveBeenCalled();
  expect(host.querySelector('pre')?.textContent).toContain('+new');
  expect(host.textContent).toContain('moon.ts');
  expect(host.textContent).not.toContain('+rejected');
  await click(
    [...host.querySelectorAll('button')].find((b) => b.textContent === 'Compare current checkout'),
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

test('chat_long_history searches, recycles and reads a streaming Bot Home', async ({
  onTestFinished,
}) => {
  onTestFinished(() => {
    vi.restoreAllMocks();
    localStorage.removeItem('mesa.chat.default.reading');
    localStorage.removeItem('mesa.chat.default.ccddbb11');
  });
  localStorage.setItem('mesa.chat.default.ccddbb11', JSON.stringify('r107'));
  const brief = '[mesa] You are Scout, a bot: monitor the lamp';
  const botRows = homeRows(
    [said('you', brief, 'prompt'), { ...said('agent', 'All clear', 'response'), turnId: 'prompt' }],
    [{ kind: 'run', id: 'run:lamp', at, source: 'Scheduled', rule: 'watch' }],
    false,
  );
  expect(turns(botRows)[0]).toMatchObject({ id: 'run:lamp', prompt: brief, reply: 'All clear' });
  const messages: ChatItem[] = [];
  for (let i = 1; i <= 108; i++) {
    const turnId = `q${i}`;
    messages.push({ ...said('you', `Survey ${i}`, turnId), turnId });
    if (i === 4)
      messages.push({
        turnId,
        from: 'steps',
        id: 'survey',
        at,
        text: 'Read schedule',
        steps: [{ id: 'file', line: 'Read dock schedule', status: 'done' }],
      });
    if (i === 3)
      messages.push({
        turnId,
        from: 'steps',
        id: 'edit',
        at,
        text: 'Edited lamp',
        steps: [
          {
            id: 'wick',
            editGroup: 'wick',
            line: 'Edit lamp',
            target: 'lamp',
            kind: 'edit',
            visible: true,
            status: 'done',
            hunk: ['-dim', '+bright'],
          },
        ],
      });
    messages.push({
      ...said('agent', i === 3 ? 'Old beacon' : i === 70 ? 'Other BEACON' : `Clear ${i}`, `r${i}`),
      turnId,
    });
  }
  const follows = fakeFollows();
  const activity = [
    {
      id: '41:0',
      at: '2026-09-28T13:00:00.000Z',
      kind: 'added' as const,
      to: 'running' as const,
      item: { id: 't-41', number: 41, title: 'Check lamp' },
    },
  ];
  const { bridge, calls } = fakeBridge({
    chat: () => envelope({ ...chatOf(messages), activity }),
    'sessions controls': () =>
      envelope({ session: 'ccddbb11', agent: 'claude', models: [], efforts: [], modes: [] }),
  });
  const onSend = vi.fn();
  const panel = (
    <ChatPanel
      sessionId="ccddbb11"
      row={managedRow('ccddbb11', { view: 'structured', bot: 'scout', home: true })}
      acting={false}
      onSend={onSend}
    />
  );
  const mount = () => renderWithMesa(panel, bridge, fakePlatform({ follow: follows.host }));
  const byId = await mount();
  const latest = () =>
    follows.push({ type: 'chat', ...chatOf(messages.slice(-40), true), activity });
  await act(async () => latest());
  const button = (label: string) =>
    document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`) ?? undefined;
  const composer = () => document.querySelector('textarea');
  expect(byId('chat-messages')[0]?.textContent).toContain('Where you left off');
  expect(byId('chat-activity')[0]?.textContent).toContain('Check lamp');
  await press(composer(), 'f', { metaKey: true });
  expect(calls).toContainEqual(['--json', 'chat', '--count', 'all', '--', 'ccddbb11']);
  expect(follows.calls.filter((c) => c[0] === 'open')).toHaveLength(1);
  const input = document.querySelector<HTMLInputElement>('input[aria-label="Find in chat"]');
  expect(input).toBe(document.activeElement);
  await fill(input, 'beacon');
  expect(document.querySelector('search mark')?.textContent).toBe('beacon');
  expect(document.querySelector('search')?.textContent).toContain('1 of 2');
  expect(document.querySelectorAll('[data-chat-row]').length).toBeLessThan(40);
  const edit = () =>
    document.querySelector<HTMLButtonElement>('[data-step-id="wick"] button') ?? undefined;
  const work = () =>
    document.querySelector<HTMLButtonElement>('[data-chat-row="worked:survey"] button') ??
    undefined;
  await click(work());
  await click(edit());
  expect(document.body.textContent).toContain('+bright');
  await press(input, 'Enter');
  expect(edit()).toBeUndefined();
  expect(document.querySelector('search')?.textContent).toContain('2 of 2');
  await press(input, 'Enter', { shiftKey: true });
  expect(edit()?.getAttribute('aria-expanded')).toBe('true');
  expect(work()?.getAttribute('aria-expanded')).toBe('true');
  await click(work());
  await press(input, 'Escape');
  expect(document.activeElement).toBe(composer());
  const action = (label: string) =>
    document.querySelector<HTMLButtonElement>(
      `[data-chat-message="r3"] button[aria-label="${label}"]`,
    ) ?? undefined;
  const marks = document.querySelectorAll<HTMLButtonElement>(
    'nav[aria-label="Turn minimap"] button',
  );
  expect(marks).toHaveLength(45);
  await press(marks[0], 'Home');
  await press(marks[0], 'ArrowDown');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Turn 2: Survey 2');
  await press(marks[0], 'End');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Turn 108: Survey 108');
  await click(action('Raw Markdown'));
  await click(action('Quote message'));
  await click(button('Turn 108: Survey 108'));
  expect(edit()).toBeUndefined();
  await click(button('Jump to quoted message'));
  expect(document.activeElement?.getAttribute('data-chat-message')).toBe('r3');
  expect(action('Show formatted message')).toBeTruthy();
  await click(button('Remove quote'));
  expect(document.body.textContent).toContain('+bright');
  expect(work()?.getAttribute('aria-expanded')).toBe('false');
  await click(button('Turn 108: Survey 108'));
  await act(async () => {
    composer()?.dispatchEvent(
      new CustomEvent('mesa-chat-jump', { bubbles: true, detail: 'survey' }),
    );
  });
  expect(work()?.getAttribute('aria-expanded')).toBe('true');
  await click(button('Turn 108: Survey 108'));
  const live = (text: string, streaming = true) =>
    act(async () =>
      follows.push({
        type: 'item',
        item: {
          ...said('agent', text, 'tail'),
          streaming: streaming ? true : undefined,
          footer: streaming ? undefined : { model: 'tern', usage: { inputTokens: 12 } },
        },
      }),
    );
  const render = vi.spyOn(markdown, 'MarkdownView');
  await live('The lighthouse is on the western shore');
  expect(document.querySelector('[data-stream-tail]')?.textContent).toContain('shore');
  const table = 'Settled paragraph\n\n| A | B |\n| --- | --- |\n| x | y |\n';
  await live(`${table}| partial`);
  expect(document.querySelector('tbody')?.textContent).toBe('xy');
  expect(document.body.textContent).not.toContain('partial');
  const region = () => document.querySelector('[aria-live="polite"].sr-only');
  expect(region()?.textContent).toBe('');
  await live(`${table}| partial | z |\n`);
  expect(document.querySelector('tbody')?.textContent).toContain('partial');
  const rich = `${table}| partial | z |\n\n\`\`\`mermaid\ngraph LR\nA-->B\n\`\`\`\n\n$x^2$\n\n\`\`\`js\nconst lamp = 1;\n\`\`\``;
  await live(rich);
  expect(render.mock.calls.filter(([p]) => p.text === 'Settled paragraph')).toHaveLength(1);
  render.mockRestore();
  await live(rich, false);
  expect(document.querySelector('[data-stream-tail]')).toBeNull();
  expect(region()?.textContent).toBe(rich);
  const announcement = region()?.firstChild;
  await live(rich, false);
  expect(region()?.firstChild).toBe(announcement);
  expect(document.querySelector('[data-turn-stats]')?.textContent).toContain('tern');
  expect(document.querySelector('[data-chat-message="tail"] pre')?.textContent).toContain(
    'graph LR',
  );
  await act(async () => {
    await import('./markdown/Equation');
  });
  expect(document.querySelector('.katex')).toBeTruthy();
  await click(button('Widen table'));
  expect(button('Fit table')).toBeTruthy();
  await click(button('Wrap lines'));
  expect(button('Unwrap lines')?.getAttribute('aria-pressed')).toBe('true');
  await click(button('Chat settings'));
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[role=radio]')].find(
      (r) => r.textContent === 'Cmd+Enter',
    ),
  );
  await click(button('Smooth streaming text'));
  await click(button('Spellcheck'));
  await click(button('Turn minimap'));
  await click(button('Show timestamps'));
  await click(byId('chat-settings-done')[0]);
  await mount();
  await act(async () => latest());
  expect(document.querySelector('nav[aria-label="Turn minimap"]')).toBeNull();
  expect(document.querySelector('[data-chat-row] time')).toBeNull();
  expect(composer()?.getAttribute('spellcheck')).toBe('false');
  await live('The light is on');
  expect(document.querySelector('[data-stream-tail]')).toBeNull();
  await live(table, false);
  expect(button('Fit table')).toBeTruthy();
  await fill(composer(), 'Keep the lamp');
  await press(composer(), 'Enter');
  expect(onSend).not.toHaveBeenCalled();
  await press(composer(), 'Enter', { metaKey: true });
  expect(onSend).toHaveBeenCalledTimes(1);
});
