// @vitest-environment happy-dom
import type { ApiCheck, ApiRequest, ApiResponse } from '@mesa/core/browser';
import { useState } from 'react';
import { expect, test, vi } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  labelled,
  PROJECTS,
  press,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { AskDialog } from '../AskDialog';
import { ProposalPanel } from '../ask/ProposalPanel';
import { type Turn, useThreads } from '../ask/threads';
import { TestsPanel } from './TestsPanel';

const failing: ApiCheck = { kind: 'status', value: 201 };
const typed: ApiCheck = { kind: 'jsonType', value: { pointer: '/errors', type: 'array' } };
const exact: ApiCheck = { kind: 'jsonEquals', value: { pointer: '/id', equals: '7' } };
const failed = { label: 'Status equals 201', passed: false, expected: '201', actual: '422' };

function Harness({ onFile }: { onFile: () => void }) {
  const threads = useThreads(['checkout']);
  const [find, setFind] = useState(false);
  const [checks, change] = useState([failing]);
  const [last, setLast] = useState<{ response: ApiResponse; checked: ApiCheck[] }>({
    response: { status: 422, elapsedMs: 3, bytes: 2, headers: [], body: '{}', outcomes: [failed] },
    checked: [failing],
  });
  const request: ApiRequest = {
    id: 'r',
    name: 'Create',
    url: 'https://shop.invalid/orders',
    method: 'POST',
    body: 'private-content',
    description: '',
    headers: [],
    folder: '',
    checks,
    settings: {
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 0,
      timeoutMs: 30000,
    },
  };
  return (
    <>
      {find && (
        <AskDialog
          {...threads}
          source={{ project: 'lantern-cove', file: 'openapi.json', checkout: '/work/review' }}
          request={request}
          response={last.response}
          projects={PROJECTS}
          sessions={[]}
          onSession={() => {}}
          onFile={onFile}
          onRequest={() => {}}
          close={() => setFind(false)}
        />
      )}
      <TestsPanel
        checks={checks}
        change={change}
        repository={{
          request,
          source: { project: 'lantern-cove', file: 'openapi.json', checkout: '/work/review' },
          projects: PROJECTS,
          onFile,
          question: threads.thread.drafts.tests,
          ask: (project, tests) => {
            threads.change(() => ({ kind: 'tests', project, drafts: { tests } }));
            setFind(true);
          },
        }}
        {...last}
        onRechecked={(response, checked, outcomes) =>
          setLast({ response: { ...response, outcomes }, checked })
        }
      />
    </>
  );
}

test('test coverage keeps a failure, adds picked suggestions and rechecks without sending', async () => {
  const lookups: string[] = [];
  const outcome = (label: string, value: string) => ({
    label,
    passed: true,
    expected: value,
    actual: value,
  });
  const array = outcome('/errors is array', 'array');
  const { bridge, calls } = fakeBridge({
    'files open': (args) => {
      expect(args).toContain('--decide');
      expect(args.slice(args.indexOf('--checkout'))).toEqual([
        '--checkout',
        '/resolved/review',
        '--line',
        '3',
        '--',
        'lantern-cove',
        'tests/orders.test.js',
      ]);
      return envelope({ in: 'mesa' });
    },
    'api investigate': (args, input) => {
      lookups.push(input ?? '');
      expect(args).toContain('--checkout=/work/review');
      expect(JSON.parse(input ?? '{}').contract).toBe('openapi.json');
      return envelope({
        coverage: {
          checkout: '/resolved/review',
          matches: [
            { path: 'tests/orders.test.js', line: 3, status: 201 },
            { path: 'tests/orders.test.js', line: 3, status: 409 },
            { path: 'tests/orders.test.js', line: 3, status: 201, skipped: true },
          ],
          cases: [
            {
              status: 422,
              name: 'Invalid input',
              test: null,
              skipped: { path: 'tests/bad.test.js', line: 7, status: 422, skipped: true },
              check: null,
              gap: 'Invalid input, expect HTTP 422.',
            },
            {
              status: 201,
              name: 'Valid request',
              test: { path: 'tests/orders.test.js', line: 3, status: 201 },
              check: false,
              gap: null,
            },
          ],
        },
        attachments: [],
        suggestion: 'Which cases are missing?',
        finding: null,
        revision: 'r1',
        prompt: null,
      });
    },
    'api check': (_, input) => {
      const { checks } = JSON.parse(input ?? '{}') as { checks: ApiCheck[] };
      return envelope({
        outcomes: checks.map((c) => (c.kind === 'status' ? failed : array)),
        suggestions: [
          { check: typed, outcome: array },
          { check: typed, outcome: array },
          { check: exact, outcome: outcome('/id equals 7', '7') },
        ],
      });
    },
  });
  const onFile = vi.fn();
  await renderWithMesa(<Harness onFile={onFile} />, bridge);
  const rows = () => [...document.querySelectorAll('li')].map((row) => row.textContent ?? '');
  expect(rows()[0]).toContain('Status code equals 201 Received 422');
  expect(labelled('Expected value 1')).toBeUndefined();

  await click(tab('Repository'));
  expect(calls).toEqual([]);
  await click(button('Find repository tests'));
  await attached();
  expect(document.querySelector('#api-ask-goal')).toBeNull();
  expect(tab('Repository (3)')).toBeDefined();
  expect(document.body.textContent).toContain('tests/orders.test.js:3 (HTTP 409)');
  expect(document.body.textContent).toContain('tests/orders.test.js:3 (HTTP 201), skipped');
  expect(lookups[0]).not.toContain('private-content');
  expect(calls.map((args) => args.slice(1, 3))).toEqual([['api', 'investigate']]);
  expect(document.body.textContent).toContain('No repository tests ran');
  for (const state of [
    'HTTP 422, invalid inputUnknown. The matching test is skipped or expected to fail: tests/bad.test.js:7',
    'HTTP 201, valid requestMatched, not run: tests/orders.test.js:3',
    'Status check executed on the captured response: failed',
  ])
    expect(document.body.textContent).toContain(state);
  await click(button('tests/orders.test.js:3'));
  await attached();
  expect(onFile).toHaveBeenCalledWith('lantern-cove', {
    path: 'tests/orders.test.js',
    line: 3,
    checkout: '/resolved/review',
  });
  await click(button('Add to question'));
  await attached();
  expect(button('Add to question')?.disabled).toBe(true);
  expect(document.querySelector<HTMLTextAreaElement>('#api-ask-goal')?.value).toContain(
    'expect HTTP 422',
  );
  await click(button('Close'));
  await click(tab('Request checks'));
  await click(button('Generate tests'));
  expect(document.body.textContent).toContain('/id equals 7');
  await click(button('Add 1 test'));
  expect(rows()[1]).toContain('/errors is type array');
  expect(labelled('Edit check 3')).toBeUndefined();
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Not run');
  await click(button('Generate tests'));
  expect(button('Add 0 tests')?.disabled).toBe(true);
  await click(button('Cancel'));
  expect(labelled('Edit check 3')).toBeUndefined();

  await click(button('Run on response'));
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Passed');
  expect(rows()[1]).toContain('Received array');

  await click(button('Add check'));
  await choose(labelled('Check type 3'), 'status');
  await fill(labelled('Expected value 3') as HTMLInputElement, '201');
  await press(labelled('Expected value 3'), 'Enter', { isComposing: true });
  expect(labelled('Expected value 3')).toBeDefined();
  // Enter closes the fields and gives the focus back to the row.
  await press(labelled('Expected value 3'), 'Enter');
  expect(labelled('Expected value 3')).toBeUndefined();
  expect(document.activeElement).toBe(labelled('Edit check 3'));
  expect(rows()[2]).toContain('Not run');
  expect(document.body.textContent).toContain(
    '1 of 2 passed on this response, HTTP 422. 1 not run yet.',
  );
  await click(labelled('Remove check 3'));

  await click(labelled('Edit check 2'));
  await fill(labelled('JSON path 2') as HTMLInputElement, 'errors');
  expect(rows()[1]).toContain('Use a path such as');
  expect(button('Run on response')?.disabled).toBe(true);
  expect(calls.map((args) => args.slice(1, 3).join(' ')).sort()).toEqual([
    'agents models',
    'api check',
    'api check',
    'api check',
    'api investigate',
    'api investigate',
    'config',
    'files open',
  ]);
});

test('test coverage drops late suggestions after a check edit and blocks stale proposals', async () => {
  let finish!: () => void;
  const { bridge } = fakeBridge({
    'api check': () =>
      new Promise((resolve) => {
        finish = () =>
          resolve(
            envelope({ outcomes: [failed], suggestions: [{ check: typed, outcome: failed }] }),
          );
      }),
  });
  const response = { status: 422, elapsedMs: 3, bytes: 2, headers: [], body: '{}' };
  function Editor() {
    const [checks, change] = useState([failing]);
    const [stale, setStale] = useState(false);
    return (
      <>
        <button type="button" onClick={() => setStale(true)}>
          Edit route
        </button>
        <TestsPanel
          checks={checks}
          change={change}
          response={response}
          stale={stale}
          onRechecked={() => {}}
        />
      </>
    );
  }
  await renderWithMesa(<Editor />, bridge);
  await click(button('Generate tests'));
  await click(tab('Repository'));
  finish();
  await attached();
  expect(button('Add 1 test')).toBeUndefined();
  await click(tab('Request checks'));
  expect(button('Add 1 test')).toBeDefined();
  await click(button('Cancel'));
  await click(button('Generate tests'));
  await click(labelled('Edit check 1'));
  await fill(labelled('Expected value 1') as HTMLInputElement, '204');
  finish();
  await attached();
  expect(document.body.textContent).not.toContain('Suggested tests');
  await click(button('Edit route'));
  expect(button('Generate tests')?.disabled).toBe(true);
  expect(button('Run on response')?.disabled).toBe(false);
});

test('test coverage edits a contract proposal, adds it once and works without the contract', async () => {
  let moved = false;
  const rule: ApiCheck = { kind: 'jsonType', value: { pointer: '/rule', type: 'string' } };
  const { bridge, calls } = fakeBridge({
    'api check': (args, input) => {
      const { contract } = JSON.parse(input ?? '{}');
      if (contract && moved) return failure('The worktree is gone.');
      if (contract) {
        expect(args).toContain('--project=lantern-cove');
        expect(contract).toEqual({ file: 'openapi.json', method: 'POST', url: '/orders' });
      }
      const missing = { label: '/rule is string', passed: false, expected: 'string' };
      return envelope({
        outcomes: [failed],
        suggestions: contract
          ? [{ check: rule, outcome: { ...missing, actual: 'Missing' }, from: 'contract' }]
          : [],
        note: null,
      });
    },
  });
  const response = { status: 422, elapsedMs: 3, bytes: 2, headers: [], body: '{}' };
  function Editor() {
    const [checks, change] = useState([failing]);
    return (
      <TestsPanel
        checks={checks}
        change={change}
        response={response}
        contract={{
          project: 'lantern-cove',
          file: 'openapi.json',
          method: 'POST',
          url: '/orders',
        }}
      />
    );
  }
  await renderWithMesa(<Editor />, bridge);
  await click(button('Generate tests'));
  expect(document.body.textContent).toContain('Fails now. Last response: Missing');
  await click(labelled('Edit /rule is string'));
  const path = () => labelled('JSON path for /rule is string') as HTMLInputElement;
  await fill(path(), 'rule');
  expect(button('Add 1 test')?.disabled).toBe(true);
  await fill(path(), '/rules');
  expect(document.body.textContent).toContain('Not run yet.');
  await click(button('Add 1 test'));
  expect(document.querySelectorAll('li')[1]?.textContent).toContain('/rules is type string');

  // The same edit again repeats a test the request has.
  await click(button('Generate tests'));
  await click(labelled('Edit /rule is string'));
  await fill(path(), '/rules');
  expect(button('Add 0 tests')?.disabled).toBe(true);
  expect(document.body.textContent).toContain('Repeated tests are added once.');
  await click(button('Cancel'));
  expect(labelled('Edit check 3')).toBeUndefined();

  moved = true;
  await click(button('Generate tests'));
  expect(document.body.textContent).toContain('Contract not used. The worktree is gone.');
  expect(calls.some((args) => args[1] === 'api' && args[2] !== 'check')).toBe(false);
});

test('test coverage starts a test session only on approval, and not once the code moved', async () => {
  const opened: string[][] = [];
  const { bridge, calls } = fakeBridge({
    open: (args) => {
      opened.push(args);
      return envelope({ id: 'cove' });
    },
  });
  let moved = true;
  const onSession = vi.fn();
  function Answered() {
    const [turn, setTurn] = useState<Turn>({
      id: 't',
      kind: 'tests',
      question: 'What is missing?',
      prompt: '',
      attachments: [],
      reused: [],
    });
    return (
      <ProposalPanel
        conversation={{
          session: 'reef',
          project: 'lantern-cove',
          runsWith: { agent: 'claude', model: '' },
          turns: [turn],
        }}
        turn={turn}
        read={{
          key: 'k',
          data: { kind: 'fix', task: 'Add the 422 case' },
          confirm: async () => !moved,
        }}
        onRequest={() => {}}
        onTurn={(patch) => setTurn({ ...turn, ...patch })}
        onSession={onSession}
      />
    );
  }
  await renderWithMesa(<Answered />, bridge);
  const ran = () => calls.filter((args) => args[1] === 'open' || args[1] === 'send');
  expect(document.body.textContent).toContain('Runs in a new worktree.');
  const task = document.querySelector<HTMLTextAreaElement>('#api-fix-t');
  if (!task) throw new Error('no task');
  await fill(task, ' ');
  expect(button('Start test session')?.disabled).toBe(true);
  await fill(task, 'Add and run the 422 case');
  expect(ran()).toEqual([]);

  // The code moved since the answer: a click starts nothing.
  await click(button('Start test session'));
  await attached();
  expect(ran()).toEqual([]);

  moved = false;
  await click(button('Start test session'));
  await attached();
  expect(opened).toHaveLength(1);
  expect(opened[0]).toContain('--worktree');
  expect(opened[0]?.join(' ')).toContain('Add and run the 422 case');
  // Approved once: only the way to its session is left.
  expect(button('Start test session')).toBeUndefined();
  await click(button('Open test session'));
  expect(onSession).toHaveBeenCalledWith('cove');
  expect(ran()).toHaveLength(1);
});

test('test coverage runs repository tests only once their task is approved', async () => {
  const sent: string[] = [];
  const { bridge, calls } = fakeBridge({
    send: (args) => {
      sent.push(args.at(-1) ?? '');
      return envelope({ id: 'reef' });
    },
  });
  const turn: Turn = {
    id: 't',
    kind: 'tests',
    question: 'What is missing?',
    prompt: '',
    attachments: [],
    reused: [],
  };
  await renderWithMesa(
    <ProposalPanel
      conversation={{
        session: 'reef',
        project: 'lantern-cove',
        checkout: '/work/review',
        runsWith: { agent: 'claude', model: '' },
        turns: [turn],
      }}
      turn={turn}
      read={{
        key: 'k',
        data: { kind: 'fix', task: 'Add the 422 case' },
        confirm: async () => true,
      }}
      onRequest={() => {}}
      onTurn={() => {}}
      onSession={() => {}}
    />,
    bridge,
  );
  expect(document.body.textContent).toContain('Repository code runs only after you approve it');
  const task = document.querySelector<HTMLTextAreaElement>('#api-fix-t');
  if (!task) throw new Error('no task');
  await fill(task, 'Add and run the 422 case');
  expect(calls.some((args) => args[1] === 'send')).toBe(false);
  await click(button('Send tests to this session'));
  await attached();
  expect(sent).toEqual(['Add and run the 422 case']);
});
