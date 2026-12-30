// @vitest-environment happy-dom
import type { ApiCheck, ApiResponse } from '@mesa/core/browser';
import { useState } from 'react';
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
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { AskDialog } from '../AskDialog';
import { useThreads } from '../ask/threads';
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
  return (
    <>
      {find && (
        <AskDialog
          {...threads}
          source={{ project: 'lantern-cove', file: 'openapi.json', checkout: '/work/review' }}
          request={{
            id: 'r',
            name: 'Create',
            url: 'https://shop.invalid/orders',
            method: 'POST',
            body: '',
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
          }}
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
        ask={() => {
          threads.change(() => ({ kind: 'tests' }));
          setFind(true);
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
      expect(args).toContain('--checkout=/work/review');
      expect(JSON.parse(input ?? '{}').contract).toBe('openapi.json');
      return envelope({
        coverage: {
          checkout: '/resolved/review',
          matches: [{ path: 'tests/orders.test.js', line: 3, status: 201 }],
          gaps: ['Invalid input, expect HTTP 422.'],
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
  expect(rows()[0]).toContain('Expected201Actual422');

  await click(button('Find project tests'));
  await attached();
  expect(document.body.textContent).toContain('No repository tests ran');
  await click(button('Add to question'));
  expect(button('Add to question')?.disabled).toBe(true);
  expect(document.querySelector<HTMLTextAreaElement>('#api-ask-goal')?.value).toContain(
    'expect HTTP 422',
  );
  await click(button('tests/orders.test.js:3'));
  await attached();
  expect(onFile).toHaveBeenCalledWith('lantern-cove', {
    path: 'tests/orders.test.js',
    line: 3,
    checkout: '/resolved/review',
  });
  await click(button('Suggest tests'));
  expect(document.body.textContent).toContain('/id equals 7');
  await click(button('Add 1 test'));
  expect(labelled('Test 2')).toHaveProperty('value', 'jsonType');
  expect(labelled('Test 3')).toBeUndefined();
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Not run');
  await click(button('Suggest tests'));
  expect(button('Add 0 tests')?.disabled).toBe(true);
  await click(button('Cancel'));
  expect(labelled('Test 3')).toBeUndefined();

  await click(button('Run on response'));
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Passed');
  expect(rows()[1]).toContain('ExpectedarrayActualarray');

  await click(button('Add test'));
  await choose(labelled('Test 3'), 'status');
  await fill(labelled('Expected value 3') as HTMLInputElement, '201');
  expect(rows()[2]).toContain('Not run');
  expect(document.body.textContent).toContain(
    '1 of 2 passed on this response, HTTP 422. 1 not run yet.',
  );
  await click(labelled('Remove test 3'));

  await fill(labelled('JSON path 2') as HTMLInputElement, 'errors');
  expect(rows()[1]).toContain('Use a path such as');
  expect(button('Run on response')?.disabled).toBe(true);
  expect(calls.map((args) => args.slice(1, 3).join(' ')).sort()).toEqual([
    'agents models',
    'api check',
    'api check',
    'api check',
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
  await click(button('Suggest tests'));
  await fill(labelled('Expected value 1') as HTMLInputElement, '204');
  finish();
  await attached();
  expect(document.body.textContent).not.toContain('Suggested tests');
  await click(button('Edit route'));
  expect(button('Suggest tests')?.disabled).toBe(true);
  expect(button('Run on response')?.disabled).toBe(false);
});
