// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import type { ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import {
  attached,
  button,
  click,
  deferred,
  envelope,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  PROJECTS,
  radio,
  renderWithMesa,
  tab,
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
const time = (minute: number) => `2026-09-25T12:${String(minute).padStart(2, '0')}:00.000Z`;

let show: (rows: TreeRow[]) => void = () => {};
let switchEnvironment: (name: string) => void = () => {};
let respond: (exchange: string) => void = () => {};
let write: (request: ApiRequest) => void = () => {};
const seen = async (
  state: 'idle' | 'working' | 'waiting-permission' | 'waiting-question',
  reply?: [string, number],
  used?: number,
) => {
  await act(async () =>
    show([
      managedRow('reef', {
        agentSessionId: 'native',
        worktree: { path: '/work/review', branch: 'review' },
        lastState: { state, confidence: 1, at: time(reply?.[1] ?? 1), source: 'hook' },
        ...(used && { context: { used, window: 200_000, at: time(5), source: 'transcript' } }),
        // The event log keeps only the start of a long reply.
        ...(reply && { lastReply: { text: `${reply[0].slice(0, 2)}...`, at: time(reply[1]) } }),
      }),
    ]),
  );
  await attached();
};
function Draft(props: {
  onRequest: (request: ApiRequest) => void;
  checkout?: string;
  interactive?: boolean;
}) {
  const [draft, setDraft] = useState(request);
  write = setDraft;
  const [sessions, setSessions] = useState<TreeRow[]>([]);
  const [environment, setEnvironment] = useState('');
  switchEnvironment = setEnvironment;
  const [exchange, setExchange] = useState('first');
  show = setSessions;
  respond = setExchange;
  const threads = useThreads(['w', draft.id], [environment, exchange]);
  return (
    <AskDialog
      key={threads.chatKey}
      {...threads}
      thread={props.interactive ? threads.thread : { ...threads.thread, kind: 'investigate' }}
      source={{ project: 'lantern-cove', checkout: props.checkout }}
      request={draft}
      response={response}
      projects={PROJECTS}
      sessions={sessions}
      onRequest={props.onRequest}
      onFile={() => {}}
      onSession={() => {}}
      close={() => {}}
    />
  );
}

/**
 * A session that answers each prompt with the next of `answers`, two minutes apart. After prompt
 * `elsewhere` it was given another task in its own session.
 */
function fixture(answers: string[], elsewhere?: number) {
  const prompts: string[] = [];
  let kind = 'request';
  let held: Promise<unknown> | undefined;
  let answered = false;
  const { bridge, calls } = fakeBridge({
    prompt: () =>
      answered
        ? envelope({
            status: 'pending',
            session: 'reef',
            id: 'q1',
            kind: 'question',
            tool: 'AskUserQuestion',
            summary: 'Which route?',
            options: [{ id: 'list', label: 'List orders' }],
            freeText: true,
          })
        : envelope({
            status: 'pending',
            session: 'reef',
            id: 'p1',
            kind: 'permission',
            tool: 'Bash',
            summary: 'Read the test file',
            options: [
              { id: 'allow', label: 'Allow' },
              { id: 'deny', label: 'Deny' },
            ],
            freeText: false,
          }),
    answer: () => {
      const prompt = answered ? 'q1' : 'p1';
      answered = true;
      return envelope({ answered: true, prompt, receipt: null });
    },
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
    'api proposal': async (_, input) => {
      await held;
      return envelope(
        kind === 'request'
          ? {
              kind,
              changes: [{ in: 'body', at: '/note', before: null, after: '"x"' }],
              request: { ...JSON.parse(input ?? '{}').request, body: '{"note":"x"}' },
            }
          : { kind },
      );
    },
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
          ...(index === elsewhere
            ? [
                { id: 'other', from: 'you', text: 'Another task', at: time(index * 2 + 1) },
                { id: 'done', from: 'agent', text: 'Done.', at: time(index * 2 + 1) },
              ]
            : []),
        ]),
      }),
  });
  return {
    bridge,
    calls,
    prompts,
    move: () => (kind = 'stale'),
    hold: (until: Promise<unknown>) => (held = until),
  };
}

test('a new answer scrolls into view, once', async () => {
  const { bridge } = fixture(['A note is required.']);
  const into = vi.fn();
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(into);
  await renderWithMesa(<Draft onRequest={() => {}} />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  await attached();
  expect(into).not.toHaveBeenCalled();
  await seen('idle', ['A note is required.', 1]);
  await seen('idle', ['A note is required.', 1]);
  expect(text()).toContain('A note is required.');
  expect(into).toHaveBeenCalledOnce();
  vi.restoreAllMocks();
});

test('investigate retest takes no paused or stopped answer, and sends its context again', async () => {
  const { bridge, prompts, calls } = fixture(
    ['Let me look.', 'Reading more.', 'A note is required.', 'No.', 'Yes.', 'Maybe.'],
    1,
  );
  await renderWithMesa(<Draft onRequest={() => {}} />, bridge);
  await attached();
  expect(button('Start session')?.disabled).toBe(true);
  expect(goal()?.placeholder).toBe('Type a question to send');
  await fill(goal(), 'Why?');
  expect(button('Start session')?.disabled).toBe(false);
  await click(button('Start session'));
  await attached();

  // Interrupted in its own session before any turn finished.
  await seen('idle');
  expect(text()).not.toContain('Let me look.');

  // A permission prompt pauses the turn: its words so far are no answer, and no follow-up goes in.
  await fill(goal(), 'And now?');
  const outside = document.createElement('input');
  document.body.append(outside);
  outside.focus();
  await seen('waiting-permission');
  expect(document.activeElement).toBe(outside);
  outside.remove();
  expect(text()).not.toContain('Let me look.');
  expect(goal()).toBeNull();
  expect(text()).toContain('Read the test file');
  await click(labelled('Allow'));
  expect(calls).toContainEqual([
    '--json',
    'answer',
    '--via',
    'app',
    '--prompt',
    'p1',
    '--',
    'reef',
    'allow',
  ]);
  await seen('working');
  await seen('waiting-question');
  expect(text()).toContain('Which route?');
  await click(document.querySelector<HTMLButtonElement>('[data-option]') ?? undefined);
  expect(calls).toContainEqual([
    '--json',
    'answer',
    '--via',
    'app',
    '--prompt',
    'q1',
    '--',
    'reef',
    'list',
  ]);
  await seen('working');
  expect(goal()?.value).toBe('And now?');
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
  // A later task finished in that session, which says nothing of this turn.
  await seen('idle', ['Done.', 3]);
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
  await seen('idle', ['No.', 7], 60);
  expect(labelled('Remove request')).toBeDefined();
  await click(button('Send follow-up'));
  await attached();
  expect(prompts[4]).toBe('Still?|POST /orders|HTTP 422|cove');

  // What was sent after a compaction stays, though its answer's use is below the one before it.
  await seen('idle', ['Yes.', 9], 65);
  await seen('idle', ['Yes.', 9], 11);
  await fill(goal(), 'Sure?');
  await click(button('Send follow-up'));
  await attached();
  expect(prompts[5]).toBe('Sure?|POST /orders|HTTP 422|cove');
  await seen('idle', ['Maybe.', 11], 12);
  expect(text()).toContain('Already in this conversation: request, response, project.');
  expect(labelled('Remove request')).toBeUndefined();
  await click(labelled('Inspect request'));
  expect(text()).toContain('POST /orders');
  await fill(goal(), 'Explain without the project');
  await click(labelled('New conversation without project'));
  await attached();
  expect(goal()?.value).toBe('Explain without the project');
  expect(labelled('Remove project')).toBeUndefined();
  expect(labelled('Remove request')).toBeDefined();
  expect(button('Continue')).toBeDefined();
  expect(prompts).toHaveLength(6);
});

test('investigate retest keeps removed context out of a new response and rechecks the code on Apply', async () => {
  const applied: ApiRequest[] = [];
  const { bridge, calls, prompts, move } = fixture(['Add a note.']);
  await renderWithMesa(<Draft onRequest={(next) => applied.push(next)} />, bridge);
  await attached();
  await click(labelled('Inspect request'));
  expect(text()).toContain('POST /orders');
  expect(prompts).toEqual([]);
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

test('investigate retest drops an Apply whose draft changed or whose dialog closed meanwhile', async () => {
  const applied: ApiRequest[] = [];
  const { bridge, hold } = fixture(['Add a note.']);
  let close: () => void = () => {};
  function Closable() {
    const [open, setOpen] = useState(true);
    close = () => setOpen(false);
    return open && <Draft onRequest={(next) => applied.push(next)} />;
  }
  await renderWithMesa(<Closable />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  await seen('idle', ['Add a note.', 1]);

  const edited = deferred();
  hold(edited.promise);
  await click(button('Apply to draft'));
  await act(async () => write({ ...request, body: '{"mine":true}' }));
  await act(async () => edited.resolve(undefined));
  await attached();
  expect(applied).toEqual([]);

  const closed = deferred();
  hold(closed.promise);
  await click(button('Apply to draft'));
  await act(async () => close());
  await act(async () => closed.resolve(undefined));
  await attached();
  expect(applied).toEqual([]);
});

test('investigate retest warns when a new conversation returns to the session holding the checkout', async () => {
  const { bridge, prompts } = fixture(['Add a note.', 'Yes.']);
  await renderWithMesa(<Draft onRequest={() => {}} checkout="/work/review" />, bridge);
  await seen('idle');
  await fill(goal(), 'Why?');
  await click(button('Ask in existing session'));
  await seen('idle', ['Add a note.', 1]);
  await click(button('New conversation'));
  await attached();
  expect(button('Ask in existing session')).toBeDefined();
  expect(text()).not.toContain('already read what you removed');
  await click(labelled('Remove request'));
  await attached();
  expect(text()).toContain(
    'The agent already read what you removed. Start a new conversation in Main checkout to leave it out.',
  );
  // The request is known to that session from any response to it.
  await act(async () => respond('second'));
  await attached();
  expect(text()).toContain('already read what you removed');
  await click(radio('Main checkout'));
  await attached();
  expect(text()).not.toContain('already read what you removed');
  expect(prompts).toHaveLength(1);
  // Closing the chat that sent it does not make the session forget.
  await click(radio('Source checkout'));
  await click(labelled('Close Chat 1'));
  await attached();
  expect(text()).toContain('already read what you removed');
});

test('beside a conversation, only the Ask AI sessions still going are listed', async () => {
  const { bridge } = fixture(['Add a note.']);
  await renderWithMesa(<Draft onRequest={() => {}} />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  const closed = (state: 'idle' | 'waiting-permission') =>
    act(async () =>
      show([
        managedRow('reef'),
        managedRow('dock', {
          apiAsk: true,
          lastState: { state, confidence: 1, at: '2026-09-25T12:00:00.000Z', source: 'hook' },
        }),
      ]),
    );
  await closed('idle');
  expect(text()).not.toContain('Other Ask AI conversations');
  await closed('waiting-permission');
  expect(text()).toContain('Other Ask AI conversations');
});

test('chat tabs keep one draft on A and three independent chats on B across another send', async () => {
  const { bridge, prompts } = fixture(['Add a note.']);
  await renderWithMesa(<Draft onRequest={() => {}} />, bridge);
  await attached();
  await fill(goal(), 'Only on A');
  await act(async () => write({ ...request, id: 'b' }));
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  await seen('idle', ['Add a note.', 1]);
  await attached();
  expect(button('Apply to draft'), text()).toBeDefined();
  await click(button('New conversation'));
  await fill(goal(), 'Second draft');
  await click(button('New conversation'));
  await fill(goal(), 'Third draft');
  await act(async () => write(request));
  expect(tab('Chat 2')).toBeUndefined();
  expect(goal()?.value).toBe('Only on A');
  await act(async () => write({ ...request, id: 'b' }));
  expect(tab('Chat 3')?.getAttribute('aria-selected')).toBe('true');
  expect(goal()?.value).toBe('Third draft');
  await click(tab('Chat 2'));
  expect(goal()?.value).toBe('Second draft');
  await click(tab('Chat 1'));
  await attached();
  expect(text()).toContain('Add a note.');
  await act(async () => respond('second'));
  await attached();
  expect(text()).toContain('earlier send');
  expect(button('Apply to draft')).toBeUndefined();
  expect(tab('Chat 3')).toBeDefined();
  await click(tab('Chat 2'));
  await click(labelled('Remove response'));
  await act(async () => switchEnvironment('another'));
  await attached();
  expect(tab('Chat 2')).toBeUndefined();
  expect(labelled('Remove response')).toBeUndefined();
  expect(button('Add response')).toBeDefined();
  expect(prompts).toHaveLength(1);
  expect(labelled('Close Chat 1')).toBeUndefined();
  // Closing one keeps the others' names, drafts and place.
  await act(async () => switchEnvironment(''));
  await attached();
  await click(labelled('Close Chat 1'));
  expect(tab('Chat 1')).toBeUndefined();
  expect(tab('Chat 2')?.getAttribute('aria-selected')).toBe('true');
  expect(goal()?.value).toBe('Second draft');
  await click(labelled('Close Chat 2'));
  expect(tab('Chat 3')?.getAttribute('aria-selected')).toBe('true');
  expect(goal()?.value).toBe('Third draft');
  expect(labelled('Close Chat 3')).toBeUndefined();
});

test('sidebar actions prepare editable proposals without sending or losing a follow-up', async () => {
  const { bridge, prompts, calls } = fixture(['Check the handler.']);
  await renderWithMesa(<Draft interactive onRequest={() => {}} />, bridge);
  await attached();
  await fill(goal(), 'Why?');
  await click(button('Start session'));
  await seen('idle', ['Check the handler.', 1]);
  await fill(goal(), 'Keep my question');
  await click(button('Fix request'));
  expect(goal()?.value).toContain('smallest correction');
  await click(button('Generate regression test'));
  expect(goal()?.value).toContain('regression test');
  await click(button('Fix in code'));
  expect(goal()?.value).toContain('code fix');
  await click(button('Ask'));
  expect(goal()?.value).toBe('Keep my question');
  await fill(goal(), 'fix it');
  await attached();
  expect(button('Investigate')?.getAttribute('aria-pressed')).toBe('true');
  expect(prompts).toHaveLength(1);
  expect(calls.some((args) => args[1] === 'api' && args[2] === 'send')).toBe(false);
});
