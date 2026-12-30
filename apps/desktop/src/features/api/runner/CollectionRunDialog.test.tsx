// @vitest-environment happy-dom
import type { ApiRequest, ApiRun } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  deferred,
  envelope,
  fakeBridge,
  fill,
  labelled,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';

test('collection run blocks scripts, orders a folder, shows row two and cancels a repeat', async () => {
  const request = (id: string, folder: string): ApiRequest => ({
    id,
    name: id,
    folder,
    method: 'GET',
    url: 'https://private-host.invalid/{{ship}}',
    headers: [],
    body: '',
    description: '',
    settings: {
      httpVersion: 'Auto',
      verifyTls: true,
      timeoutMs: 30000,
      followRedirects: false,
      maxRedirects: 10,
    },
    checks: [{ kind: 'status', value: 200 }],
  });
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [
      {
        ...request('Finish', 'Fleet'),
        runnerHooks: { input: { name: 'label', source: 'ship' }, waitMs: 5, showStatus: true },
      },
      request('Start', 'Fleet/Ships'),
      {
        ...request('Blocked', 'Fleet2'),
        requiresScript: true,
        runnerHooks: { blocked: 'package' },
      },
    ],
  };
  const workspace = { id: 'w', name: 'Local', collections: [collection], environments: [] };
  const step = (row: number, requestIndex: number, status = 200) => ({
    row,
    requestIndex,
    status,
    statusView: requestIndex === 0,
    waitMs: requestIndex === 0 ? 5 : undefined,
    elapsedMs: 15,
    bytes: 10,
    passed: status === 200,
    outcomes: [{ label: 'Status equals 200', passed: status === 200 }],
  });
  const report = {
    state: 'failed',
    planned: 4,
    failed: 1,
    steps: [step(1, 1), step(1, 0), step(2, 1), step(2, 0, 422)],
  };
  const pending = deferred();
  const runs: ApiRun[] = [];
  let cancelled: unknown;
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api run': (_, input) => {
      runs.push(JSON.parse(input ?? ''));
      return runs.length === 1 ? envelope(report) : pending.promise;
    },
    'api cancel': (_, input) => {
      cancelled = JSON.parse(input ?? '');
      pending.resolve(envelope({ state: 'cancelled', planned: 4, failed: 0, steps: [] }));
      return envelope({ cancelled: true });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  await click(button('Run collection'));
  expect(document.body.textContent).toContain(
    'A required package is unavailable at Harbor/Fleet2/Blocked',
  );
  expect(button('Send requests')?.disabled).toBe(true);
  expect(runs).toHaveLength(0);
  await choose(labelled('Run scope'), 'Fleet');
  expect(document.body.textContent).toContain('Map column ship to label');
  await click(labelled('Move Start up'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Capture JSON path from Start"]'),
    '/id',
  );
  const text = 'ship\nprivate-one\nprivate-two';
  await fill('api-run-data', text);
  await click(button('Send requests'));
  expect(runs[0]).toMatchObject({
    folder: 'Fleet',
    order: ['Start', 'Finish'],
    captures: { Start: '/id' },
    dataset: { format: 'csv', text },
    bail: false,
  });
  const row = labelled('Run results')?.querySelector('tbody tr:last-child');
  expect(row?.firstElementChild?.textContent).toBe('2');
  expect(row?.textContent).toContain('Finish');
  expect(row?.textContent).toContain('HTTP 422');
  expect(row?.textContent).toContain('Waited 5 ms');
  expect(row?.textContent).toContain('Failed - Status equals 200');
  const json = document.querySelector('[data-testid="api-run-json"]')?.textContent ?? '';
  expect(JSON.parse(json)).toEqual(report);
  expect(json).not.toContain('private-');

  await click(button('Edit run'));
  await click(labelled('Stop on failure'));
  await click(button('Send requests'));
  expect(runs[1]?.bail).toBe(true);
  expect(runs[1]?.runId).not.toBe(runs[0]?.runId);
  await click(button('Cancel run'));
  expect(cancelled).toEqual({ runId: runs[1]?.runId });
  expect(document.body.textContent).toContain('Cancelled');
  expect(calls.some((args) => args.includes('save') || args.includes('send'))).toBe(false);
});
