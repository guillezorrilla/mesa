// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import type { ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { projectSessions } from '@/features/bots/useBots';
import {
  attached,
  button,
  choose,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  PROJECTS,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';
import { AskDialog } from './AskDialog';
import { useThreads } from './ask/threads';

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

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
const ANSWER =
  'quantity must be an integer. You sent a string. Send 1 instead. See [orders.rs:42](src/orders.rs:42).\n\n```mesa-request\n[{"in":"body","at":"/quantity","value":1}]\n```';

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

test('Ask waits for the edited request and keeps a pending submission across Import', async () => {
  const urls: string[] = [];
  const pending = deferred();
  const open = vi.fn(() => pending.promise);
  const { bridge } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api investigate': (_, input) => {
      const { request, question } = JSON.parse(input ?? '{}');
      urls.push(request.url);
      return envelope({ attachments: [], suggestion: '', revision: null, prompt: question });
    },
    open,
  });
  await renderWithMesa(<Studio onSession={() => {}} onFile={() => {}} />, bridge);
  await attached();
  await row('Add order');
  await click(button('Ask AI'));
  await attached();
  await fill(goal(), 'What changed?');
  expect(button('Start session')?.disabled).toBe(false);
  const url = document.querySelector<HTMLInputElement>('[aria-label="Request URL"]');
  vi.useFakeTimers();
  try {
    await fill(url, 'https://example.invalid/a');
    await fill(url, 'https://example.invalid/ab');
    expect(button('Start session')?.disabled).toBe(true);
    expect(urls).toEqual(['https://example.invalid/orders']);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(300);
    });
  } finally {
    vi.useRealTimers();
  }
  await attached();
  expect(urls).toEqual(['https://example.invalid/orders', 'https://example.invalid/ab']);
  await click(button('Start session'));
  await attached();
  expect(open).toHaveBeenCalledTimes(1);
  await click(button('Import'));
  expect(goal()).toBeNull();
  await click(button('Cancel'));
  await click(button('Ask AI'));
  await attached();
  expect(button('Starting...')?.disabled).toBe(true);
  await click(button('Starting...'));
  expect(open).toHaveBeenCalledTimes(1);
  await act(async () => pending.resolve(failure('Could not start')));
  expect(button('Start session')?.disabled).toBe(false);
});

test('investigate retest keeps the removed project out, the conversation with its exchange, and the correction reversible', async () => {
  const opened: string[][] = [];
  const prompts: string[] = [];
  const move = vi.fn(() => envelope({ id: 'reef' }));
  let checks = 0;
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': () =>
      envelope({ status: 422, elapsedMs: 32, bytes: 2, headers: [], body: '{}', outcomes: [] }),
    'api investigate': (args, input) => {
      const { kind, question, request, sent, response, known = [] } = JSON.parse(input ?? '{}');
      const project = args.find((arg) => arg.startsWith('--project='));
      if (sent) expect(request).toBeUndefined();
      if (kind === 'tests') checks = request?.checks?.length ?? 0;
      const attachments = [
        ...(sent ? [{ kind: 'request', text: `${sent.method} original exchange` }] : []),
        ...(request
          ? [
              {
                kind: 'request',
                text: request.body.includes('private-value')
                  ? 'POST [host]/orders'
                  : 'POST [host]/orders (corrected)',
              },
            ]
          : []),
        ...(response ? [{ kind: 'response', text: `HTTP ${response.status}` }] : []),
        ...(project ? [{ kind: 'project', text: project }] : []),
      ].filter(
        (part) =>
          !known.some((old: ApiAttachment) => old.kind === part.kind && old.text === part.text),
      );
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
    'api extract': move,
    open: (args) => {
      opened.push(args);
      return envelope({ id: 'reef' });
    },
    chat: () =>
      envelope({
        messages: [
          {
            id: 'prompt',
            from: 'you',
            turnId: 't1',
            at: null,
            text: opened[0]?.find((arg) => arg.startsWith('--goal='))?.slice(7),
          },
          { id: 'answer', from: 'agent', turnId: 't1', at: null, text: ANSWER },
        ],
        count: 1,
        more: false,
      }),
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
  await click(tab('Tests'));
  await click(button('Add check'));
  await click(tab('Repository'));
  expect(button('Find repository tests')?.disabled).toBe(true);
  await click(
    document.querySelector<HTMLElement>('[aria-label^="Repository project"]') ?? undefined,
  );
  await click(
    [...document.querySelectorAll<HTMLElement>('[cmdk-item]')].find((item) =>
      item.textContent?.startsWith('lantern-cove'),
    ),
  );
  await click(button('Find repository tests'));
  await attached();
  expect(checks).toBe(1);
  expect(goal()).toBeNull();
  await click(button('Investigate'));
  await attached();
  expect(goal()?.value).toBe('Why was this input refused?');
  expect(labelled('Filter library')?.closest('aside')?.hidden).toBe(true);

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
  expect(document.querySelector('[data-asking] > [data-work] ~ .api-ask-drawer')).not.toBeNull();
  await click(button('Close'));
  expect(document.querySelector('[data-asking]')).toBeNull();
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
  expect(dialog()).toContain('Waiting for session status');
  expect(dialog()).not.toContain('agent or model is unavailable');
  expect(dialog()).toContain('Response values may be masked');
  expect(button('Send follow-up')?.disabled).toBe(true);
  expect(opened).toHaveLength(1);
  expect(opened[0]).toEqual(
    expect.arrayContaining(['--api-ask', '--no-parent', '--general', '--agent', 'claude']),
  );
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
  const answered = managedRow('reef', {
    apiAsk: true,
    lastState: { state: 'idle', confidence: 1, at, source: 'hook' },
    lastReply: { text: ANSWER, at },
  });
  await act(async () => show([answered]));
  await attached();
  expect(dialog()).toContain('quantity must be an integer. You sent a string. Send 1 instead.');
  expect(dialog()).not.toContain('Waiting for session status');
  expect(button('orders.rs:42')).toBeDefined();
  expect(dialog()).not.toContain('"in":');
  await act(async () => show([]));
  expect(dialog()).toContain('Waiting for session status');
  expect(dialog()).toContain('quantity must be an integer');
  expect(button('Send follow-up')?.disabled).toBe(true);
  await act(async () => show([answered]));
  await attached();
  await click(button('Apply to draft'));
  await attached();
  expect(dialog()).toContain('Correction applied');
  expect(dialog()).toContain('POST original exchange');
  expect(labelled('Remove request')).toBeDefined();
  expect(labelled('Remove response')).toBeUndefined();
  await click(labelled('Remove request'));
  await attached();
  await click(button('Add request'));
  await attached();
  await click(button('Undo'));
  await attached();
  expect(button('Apply to draft')).toBeDefined();

  expect(button('Suggest tests')?.getAttribute('aria-pressed')).toBe('false');
  await click(button('Ask'));
  expect(button('Ask')?.getAttribute('aria-pressed')).toBe('true');
  await attached();
  expect(dialog()).toContain('Already in this conversation: request, response.');
  expect(labelled('Remove request')).toBeUndefined();
  await fill(goal(), 'And the limit?');
  await click(button('Send follow-up'));
  await attached();
  expect(prompts).toEqual(['And the limit?']);
  // Until a new answer arrives the next prompt must include both parts again.
  expect(labelled('Remove request')).toBeDefined();
  expect(labelled('Remove response')).toBeDefined();
  await click(button('Context sent0'));
  expect(dialog()).toContain('Already in this conversation: request, response.');
  expect(dialog()).toContain('orders.rs:42');
  const regular = managedRow('reef');
  expect(projectSessions([answered], [])).toEqual([]);
  expect(projectSessions([regular], [])).toEqual([regular]);
  expect(button('Open session')).toBeUndefined();
  await click(button('Move to Sessions'));
  expect(move).toHaveBeenCalledTimes(1);
  expect(calls.find((args) => args[2] === 'extract')).toContain('reef');
  expect(opened).toHaveLength(1);
  expect(onSession).toHaveBeenCalledWith('reef');
  expect(calls.filter((args) => args[1] === 'api' && args[2] === 'send')).toHaveLength(1);
  expect(calls.some((args) => args[1] === 'api' && args[2] === 'save')).toBe(false);
});

test('a missing source checkout waits for an explicit retry in main', async () => {
  let revision = 'r1';
  function Draft() {
    const threads = useThreads(['draft']);
    return (
      <AskDialog
        {...threads}
        source={{ project: 'lantern-cove', checkout: '/work/gone' }}
        request={request('a', 'Add order')}
        projects={PROJECTS}
        sessions={[]}
        onSession={() => {}}
        onRequest={() => {}}
        onFile={() => {}}
        close={() => {}}
      />
    );
  }
  const { bridge, calls } = fakeBridge({
    'api investigate': (args, input) =>
      args.includes('--checkout=/work/gone')
        ? failure('Worktree removed')
        : envelope({
            revision,
            attachments: [],
            suggestion: '',
            prompt: JSON.parse(input ?? '{}').question,
          }),
    open: () => envelope({ id: 'main' }),
  });
  await renderWithMesa(<Draft />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  expect(dialog()).toContain('Worktree removed');
  expect(button('Start session')?.disabled).toBe(true);
  await click(radio('Main checkout'));
  await attached();
  revision = 'r2';
  await click(button('Start session'));
  await attached();
  expect(calls.some((args) => args[1] === 'open')).toBe(false);
  expect(dialog()).toContain('local evidence changed');
  await click(button('Start session'));
  await attached();
  const opens = calls.filter((args) => args[1] === 'open');
  expect(opens).toHaveLength(1);
  expect(opens[0]).toContain('lantern-cove');
  expect(opens[0]).toContain('--goal=Why?');
  expect(opens[0]).not.toContain('--checkout=/work/gone');
  expect(radio('Source checkout')).toBeUndefined();
});
