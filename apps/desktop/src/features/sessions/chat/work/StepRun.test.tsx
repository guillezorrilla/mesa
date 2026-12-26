// @vitest-environment happy-dom
import type { ChatRun } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  click,
  envelope,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
import { ChatPanel } from '../ChatPanel';

test('chat_inspectable_work keeps the live tail, inspections and checklist across follow updates', async () => {
  const follows = fakeFollows();
  const { bridge } = fakeBridge({
    'sessions controls': () =>
      envelope({ session: 'dddddddd', agent: 'claude', models: [], efforts: [], modes: [] }),
  });
  const row = managedRow('dddddddd', { view: 'structured', bot: 'scout', home: true });
  await renderWithMesa(
    <ChatPanel sessionId="dddddddd" row={row} acting={false} onSend={() => {}} />,
    bridge,
    fakePlatform({ follow: follows.host }),
  );
  const at = '2026-01-01T10:00:00.000Z';
  const start = Date.parse(at);
  const edit = {
    kind: 'edit',
    status: 'done',
    target: 'lamp',
    line: 'Edited lamp',
    editGroup: 'e1',
    added: 1,
    removed: 1,
    hunk: ['-off', '+on'],
    visible: true,
  } as const;
  const run: ChatRun = {
    at: null,
    id: 'steps:plan',
    from: 'steps',
    text: 'Updated the plan, ran 4 commands, edited 1 file',
    steps: [
      {
        id: 'plan',
        kind: 'plan',
        line: 'TodoWrite',
        status: 'done',
        plan: [{ text: 'Light lamp', status: 'in_progress' }],
      },
      {
        id: 'c1',
        kind: 'command',
        line: 'Bash pwd',
        status: 'failed',
        visible: true,
        input: '{"cmd":"pwd"}',
        output: 'No directory',
      },
      { id: 'c2', kind: 'command', line: 'Bash ls', status: 'done', visible: true },
      { ...edit, id: 'e1', hunk: [...edit.hunk] },
      { ...edit, id: 'e2', hunk: ['-on', '+brighter'] },
      { id: 'c3', kind: 'command', line: 'Bash date', status: 'done', visible: true },
      {
        id: 'c4',
        kind: 'command',
        line: 'Bash wait',
        status: 'running',
        visible: true,
        startedAt: at,
        elapsedAt: start + 10000,
        quietAt: start + 120000,
      },
      {
        id: 't',
        kind: 'thought',
        line: 'Thinking',
        status: 'running',
        visible: true,
        thinking: 'Check the wick',
      },
    ],
    edits: [{ path: 'lamp', added: 2, removed: 2 }],
  };
  const find = (id: string) => document.querySelector<HTMLElement>(`[data-step-id="${id}"]`);
  const button = (id: string) => find(id)?.querySelector('button') ?? undefined;
  const radio = (label: string) =>
    [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
      (el) => el.textContent === label,
    );
  vi.useFakeTimers();
  try {
    vi.setSystemTime(start);
    const snapshot = () => follows.push({ type: 'chat', messages: [run], count: 1, more: false });
    await act(async () => snapshot());
    expect(document.body.textContent).toContain('0 of 1 done');
    expect(find('plan')).toBeNull();
    expect(find('e2')).toBeNull();
    expect(button('e1')?.textContent).toContain('2 edits');
    expect(button('t')?.textContent).toContain('Check the wick');
    await click(button('t'));
    expect(button('t')?.getAttribute('aria-expanded')).toBe('true');
    const thought = find('t')?.querySelector('div');
    if (!thought) throw new Error('missing thinking text');
    const selection = document.getSelection();
    selection?.selectAllChildren(thought);
    const growing = {
      ...run,
      steps: run.steps.map((step) =>
        step.id === 't' ? { ...step, thinking: 'Check the wick twice' } : step,
      ),
    };
    await act(async () => follows.push({ type: 'item', item: growing }));
    expect(thought.textContent).toBe('Check the wick');
    selection?.removeAllRanges();
    document.dispatchEvent(new Event('selectionchange'));
    expect(thought.textContent).toBe('Check the wick twice');
    await click(button('e1'));
    expect(find('e1')?.querySelectorAll('pre')).toHaveLength(2);
    expect(document.querySelector('[aria-label="Edited 1 file"]')).not.toBeNull();
    await click(button('c1'));
    expect(find('c1')?.textContent).toContain('No directory');
    await click(radio('Input'));
    expect(find('c1')?.textContent).toContain('"cmd": "pwd"');
    await click(radio('Raw'));
    expect(find('c1')?.textContent).toContain('{"cmd":"pwd"}');
    await act(async () => vi.advanceTimersByTime(9999));
    expect(find('c4')?.textContent).not.toContain('10s');
    await act(async () => vi.advanceTimersByTime(1));
    expect(find('c4')?.textContent).toContain('10s');
    expect(find('c4')?.textContent).not.toContain('No output');
    await act(async () => vi.advanceTimersByTime(110000));
    expect(find('c4')?.textContent).toContain('No output for two minutes');
    await act(async () => snapshot());
    expect(document.querySelectorAll('[data-step-id="e1"]')).toHaveLength(1);
    expect(button('e1')?.getAttribute('aria-expanded')).toBe('true');
    const ended: ChatRun = {
      ...run,
      at,
      steps: run.steps.map((s) =>
        s.status === 'running' || (s.status === 'done' && s.kind === 'command')
          ? { ...s, visible: undefined, status: 'done' }
          : s,
      ),
    };
    await act(async () => follows.push({ type: 'item', item: ended }));
    expect(find('c4')).toBeNull();
    expect(find('c1')).not.toBeNull();
    expect(find('e1')?.textContent).toContain('+brighter');
    const worker = {
      id: 'worker',
      line: 'Bash mesa worker harbor',
      kind: 'command',
      status: 'done',
      workers: ['bbbbbbbb'],
    };
    await act(async () =>
      follows.push({
        type: 'chat',
        count: 3,
        more: false,
        messages: [
          { id: 'q', from: 'you', at, text: 'Check the pier' },
          { ...ended, at, steps: [worker, ...ended.steps] },
          { id: 'r', from: 'agent', at, text: 'All clear' },
        ],
        activity: [
          { id: 'run:r1', at, kind: 'run', source: 'Scheduled', rule: 'Morning check' },
          {
            id: '41:0',
            at: '2026-01-01T10:00:01.000Z',
            kind: 'added',
            to: 'running',
            item: { id: 't-41', number: 41, title: 'Check lamp' },
          },
        ],
      }),
    );
    expect(document.querySelector('[data-testid="chat-run"]')?.textContent).toContain(
      'Morning check',
    );
    expect(document.querySelector('[data-testid="chat-activity"]')?.textContent).toContain(
      'Check lamp',
    );
    expect(document.querySelector('[data-testid="worker-start-card"]')?.textContent).toContain(
      'Started 1 worker',
    );
    expect(button('c1')).toBeTruthy();
  } finally {
    vi.useRealTimers();
  }
});
