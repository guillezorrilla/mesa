// @vitest-environment happy-dom
import type { ApiRequest, ApiRun } from '@mesa/core/browser';
import { act, useState } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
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
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { fakePlatform } from '@/lib/testing/fakePlatform';
import { ApiStudioScreen } from '../ApiStudioScreen';
import { initialSettings } from '../editor/settings';
import { CollectionRunner } from './CollectionRunDialog';
import hookTimeout from './hookTimeout.json' with { type: 'json' };
import selectedRun from './selectedRun.json' with { type: 'json' };

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

const request = (id: string, folder: string): ApiRequest => ({
  id,
  name: id,
  folder,
  method: 'GET',
  url: 'https://private-host.invalid/{{ship}}',
  headers: [],
  body: '',
  description: '',
  settings: initialSettings,
  checks: [{ kind: 'status', value: 200 }],
});

test('collection run sends only the selected requests with rows from a file', async () => {
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [
      { ...request('First', 'Fleet'), requiresScript: true },
      {
        ...request('Second', 'Fleet'),
        url: 'https://private-host.invalid/finish/{{previous}}/{{ship}}',
      },
      { ...request('Third', 'Fleet'), url: 'https://private-host.invalid/start/{{ship}}' },
    ],
  };
  const runs: ApiRun[] = [];
  const { bridge } = fakeBridge({
    'api run': (_, input) => {
      runs.push(JSON.parse(input ?? ''));
      if (runs.length === 1) return failure('/collection/requests/1 - Use an individual send.');
      // The bridge sees only Second and Third, indexed from zero.
      return envelope({
        ...selectedRun,
        steps: selectedRun.steps.map((step) => ({ ...step, requestIndex: step.requestIndex - 1 })),
      });
    },
  });
  const platform = fakePlatform();
  await renderWithMesa(
    <CollectionRunner disabled={false} collection={collection} />,
    bridge,
    platform,
  );
  await click(button('Run collection'));
  await choose(labelled('Run scope'), 'Fleet');
  await click(labelled('Select all requests'));
  expect(button('Run selection')?.disabled).toBe(true);
  await click(labelled('Select all requests'));
  await click(labelled('Run First'));
  expect(document.body.textContent).toContain('2 of 3 selected');

  await click(labelled('Move Third up'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Capture JSON path from Third"]'),
    '/private-path',
  );
  await fill('api-run-timeout', '0');
  await click(tab('Data'));
  const picker = labelled('Dataset file');
  if (!picker) throw new Error('no dataset file input');
  const load = (file: File) =>
    act(async () => {
      Object.defineProperty(picker, 'files', {
        configurable: true,
        value: [file],
      });
      picker.dispatchEvent(new Event('change', { bubbles: true }));
    });
  await click(button('Cancel'));
  expect(document.body.textContent).toContain('Leave this setup?');
  await click(button('Stay'));
  await load(new File(['ship'], 'rows.txt'));
  expect(document.body.textContent).toContain(
    'Choose a .csv, .json, .ndjson, .jsonl or .xlsx file.',
  );
  const text = '[{"ship":"one"},{"ship":"two"}]';
  await load(new File([' \n\t'], 'blank.csv'));
  expect(document.body.textContent).toContain('The dataset is empty.');
  expect(button('Run selection')?.disabled).toBe(true);
  const pending = deferred();
  const slow = new File(['ship\nOld'], 'slow.csv');
  const read = slow.arrayBuffer.bind(slow);
  slow.arrayBuffer = async () => {
    await pending.promise;
    return read();
  };
  await load(slow);
  expect(button('Reading data...')?.disabled).toBe(true);
  await fill('api-run-data', 'ship\nTyped');
  expect(button('Run selection')?.disabled).toBe(false);
  await load(slow);
  await load(new File(['PK'], 'rows.xlsx'));
  await vi.waitFor(() =>
    expect(document.body.textContent).toContain('first sheet of this workbook'),
  );
  await load(new File([text], 'rows.json'));
  await act(async () => pending.resolve(undefined));
  expect(document.body.textContent).not.toContain(
    'Choose a .csv, .json, .ndjson, .jsonl or .xlsx file.',
  );
  expect(document.body.textContent).toContain('rows.json');

  await click(button('Run selection'));
  expect(runs).toHaveLength(0);
  expect(document.body.textContent).toContain('Use a run timeout of 1 to 300000 ms.');
  await fill('api-run-timeout', '500');
  await click(button('Run selection'));
  expect(runs[0]?.collection.requests.map((r) => r.id)).toEqual(['Second', 'Third']);
  expect(runs[0]).toMatchObject({
    folder: 'Fleet',
    order: ['Third', 'Second'],
    captures: { Third: '/private-path' },
    dataset: { format: 'json', text },
  });
  expect(document.body.textContent).toContain('Harbor/Fleet/Third - Use an individual send.');

  await click(button('Run selection'));
  expect(labelled('Run results')?.textContent).toContain('Third');
  const json = document.querySelector('[data-testid="api-run-json"]')?.textContent ?? '';
  expect(JSON.parse(json)).toEqual(selectedRun);
  await click(button('Export sanitized JSON'));
  expect(platform.saved).toEqual([['api-run-report.json', json]]);
  expect(json).not.toMatch(/private-|Third|Fleet|ship|rows.json/);
  await click(button('Close'));
  expect(document.body.textContent).not.toContain('Leave this setup?');
});

test('collection run blocks scripts, orders a folder, shows row two and cancels a repeat', async () => {
  const scope = 'Fleet/A/B/C/D/E';
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [
      {
        ...request('Finish', `${scope}/East`),
        runnerHooks: { input: { name: 'label', source: 'ship' }, waitMs: 5, showStatus: true },
      },
      request('Start', `${scope}/West`),
      {
        ...request('Events', 'Streaming'),
        client: { kind: 'SSE', lastEventId: '', eventName: '' },
      },
      {
        ...request('Blocked', `${scope}2`),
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
  const interrupted = {
    state: 'cancelled',
    planned: 4,
    failed: 1,
    steps: [step(1, 1), { ...step(1, 0), passed: false, waitMs: undefined, error: 'cancelled' }],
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
      pending.resolve(envelope(interrupted));
      return envelope({ cancelled: true });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  await click(button('Run collection'));
  expect(document.body.textContent).toContain('The runner cannot send SSE requests');
  expect(button('Run selection')?.disabled).toBe(true);
  await choose(labelled('Run scope'), 'Fleet');
  expect(document.body.textContent).toContain(
    `A required package is unavailable at Harbor/${scope}2/Blocked`,
  );
  expect(button('Run selection')?.disabled).toBe(true);
  await click(labelled('Run Blocked'));
  expect(button('Run selection')?.disabled).toBe(false);
  expect(runs).toHaveLength(0);
  const selector = labelled('Run scope') as HTMLSelectElement;
  expect([...selector.options].filter((o) => o.value === scope)).toHaveLength(1);
  await choose(selector, scope);
  expect(document.body.textContent).toContain('Map column ship to label');
  await click(labelled('Move Start up'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Capture JSON path from Start"]'),
    '/id',
  );
  const text = 'ship\nprivate-one\nprivate-two';
  await click(tab('Data'));
  await fill('api-run-data', text);
  await click(button('Run selection'));
  expect(runs[0]).toMatchObject({
    folder: scope,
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

  await click(tab('Requests'));
  await click(labelled('Stop on failure'));
  await click(button('Run selection'));
  expect(runs[1]?.bail).toBe(true);
  expect(runs[1]?.runId).not.toBe(runs[0]?.runId);
  await click(button('Cancel run'));
  expect(cancelled).toEqual({ runId: runs[1]?.runId });
  const stopped = labelled('Run results')?.querySelector('tbody tr:last-child');
  expect(stopped?.textContent).toContain('Cancelled after response');
  expect(stopped?.textContent).toContain('HTTP 200');
  expect(stopped?.textContent).not.toContain('Waited');
  expect(document.body.textContent).toContain('1 of 4 passed, 1 failed, 2 not run');
  expect(
    JSON.parse(document.querySelector('[data-testid="api-run-json"]')?.textContent ?? ''),
  ).toEqual(interrupted);
  expect(calls.some((args) => args.includes('save') || args.includes('send'))).toBe(false);
});

test('collection run preserves the CLI hook timeout report for a two-row dataset', async () => {
  const start = request('Start', 'Fleet');
  start.checks?.push({ kind: 'withinMs', value: 60000 }, { kind: 'withinMs', value: 60000 });
  start.runnerHooks = {
    input: { name: 'ship', source: 'item' },
    output: { name: 'orderId', source: 'data.id' },
    waitMs: 1000,
    showStatus: true,
  };
  const finish = request('Finish', 'Fleet');
  finish.url = 'https://private-host.invalid/finish/{{orderId}}/{{ship}}';
  finish.runnerHooks = { input: start.runnerHooks.input, waitMs: 5, showStatus: true };
  const collection = {
    id: 'demo',
    name: 'Demo',
    description: '',
    variables: [],
    requests: [start, finish],
  };
  const runs: ApiRun[] = [];
  const { bridge } = fakeBridge({
    'api run': (_, input) => {
      runs.push(JSON.parse(input ?? ''));
      return envelope(hookTimeout);
    },
  });
  await renderWithMesa(<CollectionRunner disabled={false} collection={collection} />, bridge);
  await click(button('Run collection'));
  expect(document.body.textContent).toContain('Capture data.id as orderId');
  await fill('api-run-timeout', '750');
  await click(labelled('Stop on failure'));
  await click(tab('Data'));
  await fill('api-run-data', 'item\nwait\none');
  await click(button('Run selection'));
  expect(runs).toHaveLength(1);
  expect(runs[0]).toMatchObject({
    collection,
    order: ['Start', 'Finish'],
    dataset: { format: 'csv', text: 'item\nwait\none' },
    timeoutMs: 750,
    bail: true,
  });
  expect(document.body.textContent).toContain('Run timed out');
  expect(document.body.textContent).toContain('0 of 4 passed, 1 failed, 3 not run');
  const results = labelled('Run results');
  expect(results?.querySelectorAll('tbody tr')).toHaveLength(1);
  expect(results?.textContent).toContain('Time limit reached after response');
  expect(results?.textContent).toContain('Passed - Response within 60000 ms');
  expect(results?.textContent).not.toContain('Waited');
  const json = document.querySelector('[data-testid="api-run-json"]')?.textContent ?? '';
  expect(JSON.parse(json)).toEqual(hookTimeout);
  expect(json).not.toContain('private-');
});

test('collection run uses the reviewed requests and environment through a same-ID library refresh', async () => {
  const original = request('Reviewed', '');
  const changed = {
    ...original,
    method: 'DELETE',
    name: 'Replacement',
    url: 'https://replacement.invalid/{{ship}}',
    settings: { ...original.settings, verifyTls: false },
  };
  let refresh: () => void;
  function Screen() {
    const [updated, setUpdated] = useState(false);
    refresh = () => setUpdated(true);
    const name = updated ? 'Updated' : 'Original';
    return (
      <CollectionRunner
        disabled={false}
        collection={{
          id: 'c',
          name: 'Fleet',
          description: '',
          variables: [],
          requests: [updated ? changed : original],
        }}
        environment={{
          id: 'e',
          name,
          variables: [{ key: 'ship', value: name, enabled: true, description: '' }],
        }}
      />
    );
  }
  const runs: ApiRun[] = [];
  const { bridge } = fakeBridge({
    'api run': (_, input) => {
      runs.push(JSON.parse(input ?? ''));
      return envelope({
        state: 'passed',
        planned: 1,
        failed: 0,
        steps: [{ row: 1, requestIndex: 0, passed: true, outcomes: [] }],
      });
    },
  });
  await renderWithMesa(<Screen />, bridge);
  await click(button('Run collection'));
  await act(async () => refresh());
  expect(document.body.textContent).not.toContain('TLS verification off');
  await click(button('Run selection'));
  expect(runs[0]?.collection.requests).toEqual([original]);
  expect(runs[0]?.variables[0]?.value).toBe('Original');
  expect(labelled('Run results')?.textContent).toContain('Reviewed');
  expect(document.body.textContent).toContain('with Original.');
  await click(button('Close'));
  await click(button('Run collection'));
  expect(document.body.textContent).toContain('TLS verification off');
  expect(document.body.textContent).toContain('with Updated.');
});

test('hiding the library during a run keeps the run and its report open', async () => {
  const collection = { id: 'c', name: 'Ships', variables: [], requests: [request('List', '')] };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'List', tabs: ['List'] },
  };
  const pending = deferred();
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api run': () => pending.promise,
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  const toggle = labelled('Toggle library');
  await click(button('Collection runner'));
  await click(document.querySelector<HTMLElement>('[data-testid="api-run-submit"]') ?? undefined);
  expect(button('Cancel run')).toBeDefined();
  await act(async () => toggle?.click());
  expect(document.querySelector('aside[hidden]')).toBeTruthy();
  expect(calls.some((args) => args.includes('cancel'))).toBe(false);
  await act(async () =>
    pending.resolve(envelope({ state: 'passed', planned: 1, failed: 0, steps: [] })),
  );
  expect(document.querySelector('[data-testid="api-run-json"]')).toBeTruthy();
});

test('collection run asks for private values once and reruns only what failed', async () => {
  const token = { key: 'Authorization', value: 'Bearer {{token}}', enabled: true, description: '' };
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [
      { ...request('Ok', ''), url: 'https://harbor.invalid/ok' },
      { ...request('Bad', ''), url: 'https://harbor.invalid/bad', headers: [token] },
    ],
  };
  const runs: ApiRun[] = [];
  const step = { elapsedMs: 1, outcomes: [] };
  const { bridge } = fakeBridge({
    'api run': (_, input) => {
      runs.push(JSON.parse(input ?? ''));
      return envelope({
        state: 'failed',
        planned: 4,
        failed: 1,
        steps: [
          { ...step, row: 1, requestIndex: 0, passed: true },
          { ...step, row: 1, requestIndex: 1, passed: true },
          { ...step, row: 2, requestIndex: 0, passed: true },
          { ...step, row: 2, requestIndex: 1, passed: false },
        ],
      });
    },
  });
  await renderWithMesa(
    <CollectionRunner disabled={false} collection={collection} />,
    bridge,
    fakePlatform(),
  );
  await click(button('Run collection'));
  await click(tab('Private values'));
  expect(document.querySelector<HTMLInputElement>('#api-run-origin')?.value).toBe(
    'https://harbor.invalid',
  );
  await fill('api-run-once-0', 'invented');
  await click(button('Run selection'));
  expect(runs[0]).toMatchObject({
    once: [{ key: 'token', value: 'invented' }],
    connection: { origin: 'https://harbor.invalid' },
  });
  expect(runs[0]?.retry).toBeUndefined();
  await click(button('Rerun failed'));
  expect(runs[1]).toMatchObject({
    order: ['Ok', 'Bad'],
    retry: [{ row: 2, requestIndex: 1 }],
    once: [{ key: 'token' }],
  });
  // A data column can supply the token, and the origin is still confirmed.
  await click(tab('Private values'));
  await fill('api-run-once-0', '');
  await click(button('Run selection'));
  expect(runs[2]).toMatchObject({ once: [], connection: { origin: 'https://harbor.invalid' } });
});

test('collection run counts a load run by its requests', async () => {
  const figures = { requests: 100, failed: 3, p50Ms: 4, p95Ms: 9, p99Ms: 9, maxMs: 12 };
  const { bridge } = fakeBridge({
    'api run': () =>
      envelope({
        state: 'failed',
        planned: 100,
        failed: 3,
        steps: [],
        load: {
          ...figures,
          users: 5,
          elapsedMs: 10000,
          perSecond: 10,
          unfinished: 2,
          byRequest: [{ ...figures, requestIndex: 0 }],
          failures: { 'HTTP 500 failed a check': 3 },
          broken: ['More than 0% failed'],
        },
      }),
  });
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [{ ...request('Ok', ''), url: 'http://127.0.0.1:9/ok' }],
  };
  await renderWithMesa(
    <CollectionRunner disabled={false} collection={collection} />,
    bridge,
    fakePlatform(),
  );
  await click(button('Run collection'));
  await click(button('Run selection'));
  const text = document.body.textContent;
  expect(text).toContain('97 of 100 passed, 3 failed');
  expect(text).not.toContain('not run');
  expect(text).toContain('2 still open at the end');
  expect(text).not.toContain('Export JUnit');
});

test('collection run shows its rules and what they left out', async () => {
  const passed = { kind: 'status', value: 200 } as const;
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    variables: [],
    requests: [
      {
        ...request('Poll', ''),
        runnerHooks: {
          skips: [{ name: 'tide', equals: 'low' }],
          jumps: [
            { to: 'Poll', when: passed, unless: true },
            { to: null, when: passed },
          ],
        },
      },
      request('Last', ''),
    ],
  };
  const step = { row: 1, outcomes: [], elapsedMs: 1 };
  const { bridge } = fakeBridge({
    'api run': () =>
      envelope({
        state: 'failed',
        planned: 4,
        failed: 1,
        steps: [
          { ...step, requestIndex: 0, status: 503, passed: true },
          { ...step, requestIndex: 0, passed: false, error: 'condition' },
          { ...step, requestIndex: 1, passed: true, skipped: true },
          { ...step, requestIndex: 1, passed: true },
        ],
      }),
  });
  await renderWithMesa(
    <CollectionRunner disabled={false} collection={collection} />,
    bridge,
    fakePlatform(),
  );
  await click(button('Run collection'));
  expect(document.body.textContent).toContain(
    'Skip if tide is "low" / Go to Poll unless its condition holds / End the row if its condition holds',
  );
  await click(button('Run selection'));
  const text = document.body.textContent;
  expect(text).toContain('2 of 4 passed, 1 failed, 1 skipped');
  expect(text).toContain('does not fit the condition for the next request');
});
