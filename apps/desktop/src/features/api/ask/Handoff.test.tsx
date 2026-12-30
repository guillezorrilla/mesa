// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import {
  attached,
  button,
  click,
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

function Draft() {
  const { thread, change, readBy } = useThreads(['draft']);
  return (
    <AskDialog
      thread={{ ...thread, kind: 'investigate' }}
      change={change}
      readBy={readBy}
      source={{ project: 'lantern-cove', checkout }}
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
      onSession={() => {}}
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
  await renderWithMesa(<Draft />, bridge);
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
});
