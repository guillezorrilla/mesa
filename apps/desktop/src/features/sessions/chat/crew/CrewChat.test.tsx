// @vitest-environment happy-dom
import type { ChatItem, SessionChat } from '@mesa/core';
import { expect, test, vi } from 'vitest';
import { type Bots, BotsContext } from '@/features/bots/useBots';
import { click, envelope, fakeBridge, managedRow, renderWithMesa } from '@/lib/testing';
import type { CrewActions } from '../../crew/CrewPanel';
import { ChatPanel } from '../ChatPanel';

const at = '2026-09-28T12:00:00.000Z';
const ago = (seconds: number) => new Date(Date.now() - seconds * 1000).toISOString();
const state = (name: string, seconds: number) => ({
  state: name,
  confidence: 1,
  at: ago(seconds),
  source: 'hook',
});
const worker = (id: string, extra: object = {}) => ({
  ...managedRow(id, { parent: 'aaaaaaaa', parentNow: 'aaaaaaaa' }),
  branch: `session/${id}`,
  ...extra,
});
const chatOf = (messages: ChatItem[]): SessionChat => ({
  messages,
  count: messages.length,
  more: false,
});
const start: ChatItem = {
  id: 'steps:1',
  at,
  text: 'Ran 1 command',
  from: 'steps',
  steps: [
    {
      id: '1',
      status: 'done',
      line: 'Bash mesa worker lantern-cove --task t-sort0000 --json',
      // zzzzzzzz was removed since.
      workers: ['bbbbbbbb', 'zzzzzzzz'],
    },
  ],
};
const long = Array.from({ length: 8 }, (_, line) => `  line ${line + 1}`);
const news: ChatItem = {
  id: 'news',
  at,
  from: 'you',
  text: [
    '[mesa] News from your child sessions, agents, not the person.',
    '- cccccccc (tide tests) reported done, succeeded:',
    '  ```untrusted-agent-text',
    ...long,
    '  ```',
    '- dddddddd (dock fees) asks you question q-dock0001:',
    '  ```untrusted-agent-text',
    '  Round dock fees per night or per stay?',
    '  ```',
    '  Answer it: mesa reports reply q-dock0001 "<answer>"',
    '- eeeeeeee (harbor map) reported failed, and needs you to act:',
    '  ```untrusted-agent-text',
    '  The tiles do not load.',
    '  ```',
    '- ffffffff (legend) reported blocked:',
    '  ```untrusted-agent-text',
    '  Needs the palette.',
    '  ```',
    '- gggggggg (berths) is waiting on a person to answer a Bash permission prompt; only a person answers it there: mesa attach gggggggg',
    'Answer a child only if it needs one.',
  ].join('\n'),
  // As Rust reads them back from the prompt (reports/prompt.rs read_prompt).
  reports: [
    {
      kind: 'done',
      child: 'cccccccc',
      childName: 'tide tests',
      text: long.map((l) => l.trim()).join('\n'),
    },
    {
      kind: 'question',
      child: 'dddddddd',
      childName: 'dock fees',
      question: 'q-dock0001',
      text: 'Round dock fees per night or per stay?',
    },
    { kind: 'failed', child: 'eeeeeeee', childName: 'harbor map', text: 'The tiles do not load.' },
    { kind: 'blocked', child: 'ffffffff', childName: 'legend', text: 'Needs the palette.' },
    {
      kind: 'waiting',
      child: 'gggggggg',
      childName: 'berths',
      text: 'Waits on a person to answer a Bash permission prompt',
    },
  ],
};

function harbor() {
  return fakeBridge({
    chat: () => envelope(chatOf([start, news])),
    sessions: () =>
      envelope([
        worker('bbbbbbbb', {
          agent: 'claude',
          model: 'claude-opus-5-5',
          taskTitle: 'Sort berths by length',
          lastState: state('working', 40),
          diff: { added: 42, removed: 7 },
        }),
        worker('cccccccc', {
          taskTitle: 'Tide table tests',
          lastState: state('done', 120),
          endedAt: ago(120),
        }),
        worker('dddddddd', { taskTitle: 'Dock fee rounding', lastState: state('idle', 60) }),
      ]),
    tasks: () => envelope({ tasks: [] }),
    gates: () => envelope({ gates: [] }),
    reports: () =>
      envelope({
        enabled: true,
        reports: [],
        questions: [
          {
            id: 'q-dock0001',
            child: 'dddddddd',
            childName: 'dock fees',
            text: 'Round dock fees per night or per stay?',
            at,
          },
        ],
      }),
  });
}

const coordinator = managedRow('aaaaaaaa', { children: ['bbbbbbbb', 'cccccccc', 'dddddddd'] });
const text = (node: Element | undefined | null) => node?.textContent?.replace(/\s+/g, ' ').trim();

async function chat(
  actions: Partial<CrewActions> = {},
  crew = true,
  bridge = harbor().bridge,
  row = coordinator,
) {
  const all: CrewActions = {
    send: vi.fn(),
    stop: vi.fn(),
    select: vi.fn(),
    setupsOf: () => [],
    ...actions,
  };
  const byTestId = await renderWithMesa(
    <ChatPanel
      sessionId="aaaaaaaa"
      row={row}
      acting={false}
      onSend={() => {}}
      {...(crew ? { crew: all, crewStamp: '' } : {})}
    />,
    bridge,
  );
  return { byTestId, actions: all };
}

test('a mesa worker call shows as one card, a row per worker it started, live from the crew', async () => {
  const { byTestId, actions } = await chat();
  const [card] = byTestId('worker-start-card');
  expect(text(card?.querySelector('header'))).toContain('Started 2 workers');
  const [known, removed] = byTestId('worker-start-row');
  expect(known?.dataset.known).toBe('true');
  expect(text(known)).toContain('Sort berths by length');
  expect(text(known)).toContain('claude · Opus 5.5');
  expect(text(byTestId('worker-start-state')[0])).toMatch(/^Working for/);
  expect(text(known)).toContain('+42');
  // A worker the crew no longer holds: what the transcript knows, its id.
  expect(removed?.dataset.known).toBe('false');
  expect(text(removed)).toBe('zzzzzzzzNot in this crew any more');
  await click(known?.querySelector('[aria-label="Open Sort berths by length"]') ?? undefined);
  expect(actions.select).toHaveBeenCalledWith('bbbbbbbb');
  await click(known?.querySelector('[aria-label="Message Sort berths by length"]') ?? undefined);
  expect(document.querySelector('[aria-label="Message for Sort berths by length"]')).not.toBeNull();
});

test('a delivery of child reports shows as one card, a row per report, the first that needs you open', async () => {
  const { byTestId } = await chat();
  const rows = byTestId('report-row');
  expect(rows.map((row) => row.dataset.kind)).toEqual([
    'done',
    'question',
    'failed',
    'blocked',
    'waiting',
  ]);
  expect(text(rows[0])).toContain('Tide table tests');
  // The question is the first that needs you: open, with its reply field.
  expect(rows[1]?.querySelector('button')?.getAttribute('aria-expanded')).toBe('true');
  expect(rows[1]?.querySelector('[aria-label="Answer Dock fee rounding"]')).not.toBeNull();
  expect(rows[0]?.querySelector('[data-testid="report-text"]')).toBeNull();
  // A report longer than six lines folds until Show all.
  await click(rows[0]?.querySelector('button') ?? undefined);
  expect(byTestId('report-text')[0]?.className).toContain('line-clamp-6');
  // Show as sent gives the prompt as typed.
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Show as sent'),
  );
  expect(text(byTestId('report-card')[0])).toContain('[mesa] News from your child sessions');
});

test('bot reviews that reported done are grouped even while their sessions stay open', async () => {
  const reviews = ['11111111', '22222222', '33333333', '44444444'].map((id, index) =>
    worker(id, {
      bot: 'reviews',
      lastState: state(index === 3 ? 'working' : 'idle', 10),
      report: { kind: 'done', at: ago(20), message: 'Reviewed' },
    }),
  );
  const { bridge } = fakeBridge({
    chat: () => envelope(chatOf([])),
    sessions: () => envelope(reviews),
    tasks: () => envelope({ tasks: [] }),
    gates: () => envelope({ gates: [] }),
    reports: () => envelope({ enabled: true, reports: [], questions: [] }),
  });
  const home = managedRow('aaaaaaaa', {
    bot: 'reviews',
    home: true,
    children: reviews.map((r) => r.id),
  });
  const { byTestId } = await chat({}, true, bridge, home);
  expect(text(byTestId('crew-strip')[0])).toContain('1 active · 3 finished');
  await click(byTestId('crew-done-chip')[0]);
  expect(byTestId('crew-chip').map((chip) => chip.dataset.phase)).toEqual([
    'working',
    'done',
    'done',
    'done',
  ]);
});

test('the crew strip shows live workers by need, finished ones grouped, a chip opening its worker', async () => {
  const { byTestId, actions } = await chat();
  const chips = byTestId('crew-chip');
  expect(chips.map((chip) => chip.dataset.phase)).toEqual(['needs-you', 'working']);
  expect(text(byTestId('crew-done-chip')[0])).toBe('1 done');
  await click(chips[1]);
  expect(actions.select).toHaveBeenCalledWith('bbbbbbbb');
  await click(byTestId('crew-done-chip')[0]);
  expect(byTestId('crew-chip').map((chip) => text(chip))).toContainEqual(
    expect.stringMatching(/^Tide table tests, Done/),
  );
});

test('without a crew to read, the cards show what the transcript knows and no strip', async () => {
  const { byTestId } = await chat({}, false);
  expect(byTestId('worker-start-row').map((row) => text(row))).toEqual(['bbbbbbbb', 'zzzzzzzz']);
  expect(byTestId('report-row').map((row) => text(row?.querySelector('button span'))).length).toBe(
    5,
  );
  expect(byTestId('crew-strip')).toEqual([]);
});

test('a worker the crew does not hold shows its name while its session is there', async () => {
  const { bridge } = fakeBridge({ chat: () => envelope(chatOf([start])) });
  const bots = {
    ofSession: () => undefined,
    sessions: [managedRow('bbbbbbbb', { taskTitle: 'Sort berths by length' })],
  } as unknown as Bots;
  const byTestId = await renderWithMesa(
    <BotsContext value={bots}>
      <ChatPanel sessionId="aaaaaaaa" acting={false} onSend={() => {}} />
    </BotsContext>,
    bridge,
  );
  expect(byTestId('worker-start-row').map((row) => row.textContent)).toEqual([
    'Sort berths by length',
    'zzzzzzzz',
  ]);
});
