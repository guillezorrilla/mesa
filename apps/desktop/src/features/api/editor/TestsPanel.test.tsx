// @vitest-environment happy-dom
import type { ApiCheck, ApiResponse } from '@mesa/core/browser';
import { useState } from 'react';
import { expect, test } from 'vitest';
import { button, click, envelope, fakeBridge, fill, labelled, renderWithMesa } from '@/lib/testing';
import { TestsPanel } from './TestsPanel';

const failing: ApiCheck = { kind: 'status', value: 201 };
const typed: ApiCheck = { kind: 'jsonType', value: { pointer: '/errors', type: 'array' } };
const exact: ApiCheck = { kind: 'jsonEquals', value: { pointer: '/id', equals: '7' } };
const failed = { label: 'Status equals 201', passed: false, expected: '201', actual: '422' };

function Harness() {
  const [checks, change] = useState([failing]);
  const [last, setLast] = useState<{ response: ApiResponse; checked: ApiCheck[] }>({
    response: { status: 422, elapsedMs: 3, bytes: 2, headers: [], body: '{}', outcomes: [failed] },
    checked: [failing],
  });
  return (
    <TestsPanel
      checks={checks}
      change={change}
      ask={() => {}}
      {...last}
      onRechecked={(response, checked, outcomes) =>
        setLast({ response: { ...response, outcomes }, checked })
      }
    />
  );
}

test('test coverage keeps a failure, adds picked suggestions and rechecks without sending', async () => {
  const outcome = (label: string) => ({ label, passed: true, expected: 'x', actual: 'x' });
  const { bridge, calls } = fakeBridge({
    'api check': (_, input) => {
      const { checks } = JSON.parse(input ?? '{}') as { checks: ApiCheck[] };
      return envelope({
        outcomes: checks.map((c) => (c.kind === 'status' ? failed : outcome('/errors is array'))),
        suggestions: [
          { check: typed, outcome: outcome('/errors is array') },
          { check: exact, outcome: outcome('/id equals 7') },
        ],
      });
    },
  });
  await renderWithMesa(<Harness />, bridge);
  const rows = () => [...document.querySelectorAll('li')].map((row) => row.textContent ?? '');
  expect(rows()[0]).toContain('Expected201Actual422');

  await click(button('Suggest tests'));
  expect(document.body.textContent).toContain('/id equals 7');
  await click(button('Add 1 test'));
  expect(labelled('Test 2')).toHaveProperty('value', 'jsonType');
  expect(labelled('Test 3')).toBeUndefined();
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Not run');

  await click(button('Run on response'));
  expect(rows()[0]).toContain('Failed');
  expect(rows()[1]).toContain('Passed');

  await fill(labelled('JSON path 2') as HTMLInputElement, 'errors');
  expect(rows()[1]).toContain('Use a path such as');
  expect(button('Run on response')?.disabled).toBe(true);
  expect(calls.every((args) => args.includes('check'))).toBe(true);
});
