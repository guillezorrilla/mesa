// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import {
  attached,
  button,
  click,
  deferred,
  envelope,
  fakeBridge,
  managedRow,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { AskDialog } from '../AskDialog';
import { useThreads } from './threads';

const at = '2026-09-25T12:01:00.000Z';
const later = '2026-09-25T12:02:00.000Z';
const checkout = '/work/review';
const question = 'Why was the order refused?';
const answer = 'The handler requires a note.';
const other = 'Unrelated answer';

let leave = () => {};
function Draft(props: { checkout?: string; onSession: (id: string) => void }) {
  const threads = useThreads(['draft']);
  const [left, setLeft] = useState(false);
  leave = () => setLeft(true);
  if (left) return null;
  return (
    <AskDialog
      {...threads}
      thread={{ ...threads.thread, kind: 'investigate' }}
      source={{ project: 'lantern-cove', checkout: props.checkout }}
      request={{
        id: 'a',
        name: 'Create order',
        method: 'POST',
        url: 'https://shop.invalid/orders',
        headers: [],
        body: '{}',
        description: '',
        folder: '',
        settings: {
          httpVersion: 'Auto',
          verifyTls: true,
          followRedirects: false,
          maxRedirects: 0,
          timeoutMs: 30000,
        },
      }}
      projects={PROJECTS}
      sessions={[
        managedRow('reef', {
          worktree: { path: checkout, branch: 'review' },
          lastState: { state: 'idle', confidence: 1, at, source: 'hook' },
          lastReply: { text: answer, at },
        }),
      ]}
      onRequest={() => {}}
      onFile={() => {}}
      onSession={props.onSession}
      close={() => {}}
    />
  );
}

test('a held checkout uses its session, matching the submitted turn before handing off a fix', async () => {
  const sent: string[] = [];
  const earlier = [
    { id: 'old', from: 'you', text: question, at },
    { id: 'before', from: 'agent', text: 'Old answer', at },
  ];
  const { bridge, calls } = fakeBridge({
    'api investigate': (_, input) =>
      envelope({
        attachments: [],
        suggestion: question,
        revision: 'r1',
        prompt: JSON.parse(input ?? '{}').question,
      }),
    chat: () =>
      envelope({
        count: sent.length ? 3 : 1,
        more: false,
        messages: sent.length
          ? [
              ...earlier,
              { id: 'ours', from: 'you', text: question, turnId: 't1', at },
              { id: 'reply', from: 'agent', text: answer, turnId: 't1', at },
              { id: 'other', from: 'you', text: 'Different task', turnId: 't2', at: later },
              { id: 'last', from: 'agent', text: other, turnId: 't2', at: later },
            ]
          : earlier,
      }),
    send: (args) => {
      expect(args).toContain('reef');
      sent.push(args.at(-1) ?? '');
      return envelope({ id: 'reef' });
    },
    'api proposal': (_, input) => {
      expect(JSON.parse(input ?? '{}').reply).toBe(answer);
      return envelope({ kind: 'fix', task: 'Make note optional' });
    },
  });
  const onSession = vi.fn();
  await renderWithMesa(<Draft checkout={checkout} onSession={onSession} />, bridge);
  await attached();
  await click(button('Ask in existing session'));
  await attached();
  expect(document.body.textContent).toContain(answer);
  expect(document.body.textContent).not.toContain(other);
  expect(sent).toEqual([question]);
  await click(button('Send fix to this session'));
  await attached();
  expect(sent).toEqual([question, 'Make note optional']);
  expect(calls.some((args) => args[1] === 'open')).toBe(false);
  expect(onSession.mock.calls).toEqual([['reef']]);
});

test.each([
  ['opens as soon as it starts, in the mode sessions start in', false],
  ['takes nobody to it once they left Ask AI', true],
])('a fix session %s', async (_, leaves) => {
  const opened: string[][] = [];
  const pending = deferred();
  const { bridge } = fakeBridge({
    'api investigate': (_, input) =>
      envelope({
        attachments: [],
        suggestion: question,
        revision: 'r1',
        prompt: JSON.parse(input ?? '{}').question,
      }),
    open: (args) => {
      opened.push([...args]);
      return opened.length === 1 ? envelope({ id: 'reef' }) : pending.promise;
    },
    chat: () =>
      envelope({
        count: 2,
        more: false,
        messages: [
          { id: 'ours', from: 'you', text: question, turnId: 't1', at },
          { id: 'reply', from: 'agent', text: answer, turnId: 't1', at },
        ],
      }),
    'api proposal': () => envelope({ kind: 'fix', task: 'Make note optional' }),
  });
  const onSession = vi.fn();
  await renderWithMesa(<Draft onSession={onSession} />, bridge);
  await attached();
  await click(button('Start session'));
  await attached();
  expect(onSession).not.toHaveBeenCalled();
  await click(button('Start fix session'));
  if (leaves) await act(async () => leave());
  await act(async () => pending.resolve(envelope({ id: 'mender' })));
  await attached();
  expect(opened).toHaveLength(2);
  expect(opened[1]?.join(' ')).toContain('Make note optional');
  expect(opened[1]?.join(' ')).not.toContain('mode');
  expect(onSession.mock.calls).toEqual(leaves ? [] : [['mender']]);
});
