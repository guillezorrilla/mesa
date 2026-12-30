// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import type { ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  click,
  envelope,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { AskDialog } from '../AskDialog';
import { useThreads } from './threads';

const request: ApiRequest = {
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
};
const response = { status: 422, elapsedMs: 1, bytes: 2, headers: [], body: '{}', outcomes: [] };
const text = () => document.body.textContent ?? '';
const goal = () => document.querySelector<HTMLTextAreaElement>('#api-ask-goal');
const time = (minute: number) => `2026-09-25T12:0${minute}:00.000Z`;

let show: (rows: TreeRow[]) => void = () => {};
let respond: (exchange: string) => void = () => {};
const seen = async (
  state: 'idle' | 'working' | 'waiting-permission',
  reply?: [string, number],
  used?: number,
) => {
  await act(async () =>
    show([
      managedRow('reef', {
        agentSessionId: 'native',
        lastState: { state, confidence: 1, at: time(reply?.[1] ?? 1), source: 'hook' },
        ...(used && { context: { used, window: 200_000, at: time(5), source: 'transcript' } }),
        ...(reply && { lastReply: { text: reply[0], at: time(reply[1]) } }),
      }),
    ]),
  );
  await attached();
};
function Draft({ onRequest }: { onRequest: (request: ApiRequest) => void }) {
  const [sessions, setSessions] = useState<TreeRow[]>([]);
  const [exchange, setExchange] = useState('first');
  show = setSessions;
  respond = setExchange;
  const { thread, change } = useThreads(['w', 'a'], ['', exchange]);
  return (
    <AskDialog
      thread={{ ...thread, kind: 'investigate' }}
      change={change}
      source={{ project: 'lantern-cove' }}
      request={request}
      response={response}
      projects={PROJECTS}
      sessions={sessions}
      onRequest={onRequest}
      onFile={() => {}}
      onSession={() => {}}
      close={() => {}}
    />
  );
}

/** A session that answers each prompt with the next of `answers`, a minute after the last. */
function fixture(answers: string[]) {
  const prompts: string[] = [];
  let kind = 'request';
  const { bridge, calls } = fakeBridge({
    'api investigate': (args, input) => {
      const { question, request, response, known = [] } = JSON.parse(input ?? '{}');
      const parts: ApiAttachment[] = [];
      if (request) parts.push({ kind: 'request', text: 'POST /orders' });
      if (response) parts.push({ kind: 'response', text: 'HTTP 422' });
      if (args.includes('--project=lantern-cove')) parts.push({ kind: 'project', text: 'cove' });
      const attachments = parts.filter(
        (part) =>
          !known.some((old: ApiAttachment) => old.kind === part.kind && old.text === part.text),
      );
      return envelope({
        attachments,
        suggestion: '',
        revision: 'r1',
        prompt: question ? [question, ...attachments.map((each) => each.text)].join('|') : null,
      });
    },
    'api proposal': (_, input) =>
      envelope(
        kind === 'request'
          ? {
              kind,
              changes: [{ in: 'body', at: '/note', before: null, after: '"x"' }],
              request: { ...JSON.parse(input ?? '{}').request, body: '{"note":"x"}' },
            }
          : { kind },
      ),
    open: (args) => {
      prompts.push(args.find((arg) => arg.startsWith('--goal='))?.slice(7) ?? '');
      return envelope({ id: 'reef', agentSessionId: 'native' });
    },
    send: (args) => {
      prompts.push(args.at(-1) ?? '');
      return envelope({ id: 'reef' });
    },
    interrupt: () => envelope({ session: 'reef', interrupted: true, receipt: null }),
    chat: () =>
      envelope({
        count: prompts.length,
        more: false,
        messages: prompts.flatMap((prompt, index) => [
          { id: `p${index}`, from: 'you', text: prompt, at: time(index * 2) },
          { id: `a${index}`, from: 'agent', text: answers[index], at: time(index * 2) },
        ]),
      }),
  });
  return { bridge, calls, prompts, move: () => (kind = 'stale') };
}

test('investigate retest takes no paused or stopped answer, and sends its context again', async () => {
  const { bridge, prompts } = fixture([
    'Let me look.',
    'Reading more.',
    'A note is required.',
    'No.',
    'Yes.',
  ]);
  await renderWithMesa(<Draft onRequest={() => {}} />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  await attached();

  // Interrupted in its own session before any turn finished.
  await seen('idle');
  expect(text()).not.toContain('Let me look.');

  // A permission prompt pauses the turn: its words so far are no answer, and no follow-up goes in.
  await seen('waiting-permission');
  expect(text()).not.toContain('Let me look.');
  await fill(goal(), 'And now?');
  expect(button('Send follow-up')?.disabled).toBe(true);
  await seen('working');
  await click(button('Stop'));
  await seen('idle');
  expect(text()).not.toContain('Let me look.');
  expect(text()).toContain('You stopped this answer.');
  await click(button('Send follow-up'));
  await attached();
  expect(prompts[1]).toBe('And now?|POST /orders|HTTP 422|cove');

  // Interrupted in its own session: the last finished turn is older than this prompt.
  await seen('idle', ['An older answer', 1]);
  expect(text()).not.toContain('Reading more.');
  await fill(goal(), 'Try again');
  await click(button('Send follow-up'));
  await attached();
  await seen('idle', ['A note is required.', 5], 40);
  expect(text()).toContain('A note is required.');

  // An answered conversation carries nothing twice, even from before the turn that left it out.
  await fill(goal(), 'Which rule?');
  await click(button('Send follow-up'));
  await attached();
  expect(prompts[3]).toBe('Which rule?');

  // A smaller context use is a compaction, so the next question brings everything again.
  await seen('idle', ['No.', 7], 45);
  await fill(goal(), 'Still?');
  expect(labelled('Remove request')).toBeUndefined();
  await seen('idle', ['No.', 7], 10);
  expect(labelled('Remove request')).toBeDefined();
  await click(button('Send follow-up'));
  await attached();
  expect(prompts[4]).toBe('Still?|POST /orders|HTTP 422|cove');
});

test('investigate retest keeps removed context out of a new response and rechecks the code on Apply', async () => {
  const applied: ApiRequest[] = [];
  const { bridge, calls, prompts, move } = fixture(['Add a note.']);
  await renderWithMesa(<Draft onRequest={(next) => applied.push(next)} />, bridge);
  await attached();
  await click(labelled('Remove request'));
  await click(labelled('Remove project'));
  await attached();
  await act(async () => respond('second'));
  await attached();
  expect(labelled('Remove response')).toBeDefined();
  expect(labelled('Remove request')).toBeUndefined();
  expect(labelled('Remove project')).toBeUndefined();

  await fill(goal(), 'Why?');
  await click(button('Start session'));
  // Only what was shown goes, to a session outside the project.
  expect(prompts).toEqual(['Why?|HTTP 422']);
  expect(calls.find((args) => args[1] === 'open')).toContain('--general');
  await seen('idle', ['Add a note.', 1]);
  await click(button('Add request'));
  await attached();
  expect(labelled('Remove request')).toBeDefined();
  expect(labelled('Remove response')).toBeUndefined();
  await click(labelled('Remove request'));
  await attached();
  expect(button('Apply to draft')).toBeDefined();
  move();
  await click(button('Apply to draft'));
  await attached();
  expect(applied).toEqual([]);
  expect(text()).toContain('Inconclusive: the code changed');
  expect(prompts).toHaveLength(1);
  expect(calls.some((args) => args[1] === 'api' && args[2] === 'send')).toBe(false);
});
