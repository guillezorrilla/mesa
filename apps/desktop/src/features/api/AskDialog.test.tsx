// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import type { ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  envelope,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  PROJECTS,
  radio,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';

const settings = {
  httpVersion: 'Auto',
  verifyTls: true,
  followRedirects: false,
  maxRedirects: 10,
  timeoutMs: 30000,
};
const request = (id: string, name: string): ApiRequest => ({
  id,
  name,
  folder: '',
  method: 'POST',
  url: 'https://example.invalid/orders',
  description: '',
  headers: [],
  body: '{"quantity":"private-value"}',
  settings,
});
const workspace = {
  id: 'w',
  name: 'Local',
  environments: [{ id: 'e', name: 'Staging', variables: [] }],
  collections: [
    {
      id: 'c',
      name: 'Harbor',
      description: '',
      variables: [],
      requests: [request('a', 'Add order'), request('b', 'Add buoy')],
    },
  ],
};
const ANSWER = 'Correct the request. See [orders.rs:42](src/orders.rs:42).';

let show: (rows: TreeRow[]) => void = () => {};
function Studio(props: { onSession: (id: string) => void; onFile: () => void }) {
  const [sessions, setSessions] = useState<TreeRow[]>([]);
  show = setSessions;
  return <ApiStudioScreen projects={PROJECTS} sessions={sessions} {...props} />;
}
const row = (name: string) =>
  click(
    [...document.querySelectorAll<HTMLElement>('aside li button')].find((b) =>
      b.textContent?.includes(name),
    ),
  );
const goal = () => document.querySelector<HTMLTextAreaElement>('#api-ask-goal');
const dialog = () => document.querySelector('[data-testid="api-ask"]')?.textContent ?? '';

test('investigate retest keeps the removed project out, the conversation with its exchange, and the correction reversible', async () => {
  const opened: string[][] = [];
  const prompts: string[] = [];
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': () =>
      envelope({ status: 422, elapsedMs: 32, bytes: 2, headers: [], body: '{}', outcomes: [] }),
    'api investigate': (args, input) => {
      const { kind, question, request, response } = JSON.parse(input ?? '{}');
      const project = args.find((arg) => arg.startsWith('--project='));
      const attachments = [
        ...(request ? [{ kind: 'request', text: 'POST [host]/orders' }] : []),
        ...(response ? [{ kind: 'response', text: `HTTP ${response.status}` }] : []),
        ...(project ? [{ kind: 'project', text: project }] : []),
      ];
      return envelope({
        attachments,
        finding: { kind: 'validation', title: 'The API refused the input with HTTP 422' },
        suggestion: kind === 'investigate' ? 'Why was this input refused?' : '',
        revision: project ? 'r1' : null,
        prompt: question ? [question, ...attachments.map((each) => each.text)].join('\n') : null,
      });
    },
    'api proposal': (_, input) => {
      const { request } = JSON.parse(input ?? '{}');
      return envelope({
        kind: 'request',
        changes: [{ in: 'body', at: '/quantity', before: 'private-value', after: '1' }],
        request: { ...request, body: '{"quantity":1}' },
      });
    },
    open: (args) => {
      opened.push(args);
      return envelope({ id: 'reef' });
    },
    send: (args) => {
      prompts.push(args.at(-1) ?? '');
      return envelope({ id: 'reef' });
    },
  });
  const onSession = vi.fn();
  await renderWithMesa(<Studio onSession={onSession} onFile={() => {}} />, bridge);
  await attached();
  await row('Add order');
  await click(document.querySelector<HTMLElement>('button[type="submit"]') ?? undefined);
  await click(button('Investigate'));
  await attached();
  expect(goal()?.value).toBe('Why was this input refused?');

  // The project goes on, then off, and stays off through a close and another request.
  await click(document.querySelector<HTMLElement>('[aria-label^="Project"]') ?? undefined);
  await click(
    [...document.querySelectorAll<HTMLElement>('[cmdk-item]')].find((item) =>
      item.textContent?.startsWith('lantern-cove'),
    ),
  );
  await attached();
  await click(labelled('Remove project'));
  await attached();
  expect(labelled('Remove project')).toBeUndefined();
  await fill(goal(), 'Which field is wrong?');
  await click(button('Close'));
  await row('Add buoy');
  await click(button('Ask AI'));
  await attached();
  expect(goal()?.value).toBe('');
  await click(button('Close'));
  await row('Add order');
  await click(button('Investigate'));
  await attached();
  expect(labelled('Remove project')).toBeUndefined();
  expect(goal()?.value).toBe('Which field is wrong?');

  await click(button('Start session'));
  await attached();
  expect(opened).toHaveLength(1);
  expect(opened[0]).toEqual(expect.arrayContaining(['--general', '--agent', 'claude']));
  const sent = opened[0]?.find((arg) => arg.startsWith('--goal='));
  expect(sent).toBe('--goal=Which field is wrong?\nPOST [host]/orders\nHTTP 422');
  expect(sent).not.toContain('private-value');

  // Another environment is another exchange; the first one still holds its turn and context.
  await click(button('Close'));
  await choose(labelled('Active environment'), 'e');
  await click(button('Ask AI'));
  await attached();
  expect(dialog()).not.toContain('Which field is wrong?');
  await click(button('Close'));
  await choose(labelled('Active environment'), '');
  await click(button('Ask AI'));
  await attached();
  expect(dialog()).toContain('Which field is wrong?');
  expect(dialog()).toContain('Context sent2');

  const at = '2026-09-25T12:01:00.000Z';
  await act(async () =>
    show([
      managedRow('reef', {
        lastState: { state: 'idle', confidence: 1, at, source: 'hook' },
        lastReply: { text: ANSWER, at },
      }),
    ]),
  );
  await attached();
  expect(button('orders.rs:42')).toBeDefined();
  await click(button('Apply to draft'));
  await attached();
  expect(dialog()).toContain('Correction applied');
  await click(button('Undo'));
  await attached();
  expect(button('Apply to draft')).toBeDefined();

  await click(radio('Ask'));
  await attached();
  await fill(goal(), 'And the limit?');
  await click(button('Send follow-up'));
  await attached();
  expect(prompts).toEqual(['And the limit?\nPOST [host]/orders\nHTTP 422']);
  expect(dialog()).toContain('orders.rs:42');
  await click(button('Open session'));
  expect(onSession).toHaveBeenCalledWith('reef');
  expect(calls.filter((args) => args[1] === 'api' && args[2] === 'send')).toHaveLength(1);
  expect(calls.some((args) => args[1] === 'api' && args[2] === 'save')).toBe(false);
});
