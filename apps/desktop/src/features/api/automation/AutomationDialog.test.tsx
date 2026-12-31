// @vitest-environment happy-dom
import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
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
  tab,
} from '@/lib/testing';
import { LocalAutomation } from './LocalAutomation';

test('automation run uses only the sanitized loopback example, shows retries and pauses', async () => {
  const actions: ApiAutomationAction[] = [];
  const pending = deferred();
  const waiting = deferred();
  let cancelled: unknown;
  const data: ApiAutomation = {
    installed: false,
    webhook: null,
    notification: null,
    monitor: {
      flow: { endpoint: '/health', map: 'ok', onTrue: 'pass', onFalse: 'fail' },
      seconds: 60,
      retries: 1,
      route: '/health',
      example: { ok: true, failFirst: 0 },
      nextAt: null,
      missed: 0,
      requests: 0,
      unmatched: 0,
      history: [],
    },
  };
  const { bridge } = fakeBridge({
    'api automation': (_, stdin) => {
      const action: ApiAutomationAction = JSON.parse(stdin ?? '');
      actions.push(action);
      delete data.diagnosis;
      delete data.replay;
      data.notification = null;
      if (action.action === 'configure') {
        data.monitor.example = action.example;
        data.monitor.flow = action.flow;
      }
      if (action.action === 'run') return pending.promise;
      if (action.action === 'capture') return waiting.promise;
      if (action.action === 'replay') {
        data.webhook = null;
        data.replay = { status: 200, ok: true, passed: true };
      }
      if (action.action === 'diagnose')
        data.diagnosis = {
          id: action.id,
          agent: action.agent,
          input: { statuses: [503, 503], branch: 'verify', mapped: false, verification: 422 },
          output: 'mapping',
        };
      if (action.action === 'resume') {
        data.monitor.nextAt = Date.now() + 60000;
        data.notification = 'failed';
        data.monitor.history = [
          {
            at: 1,
            id: 'run-1',
            flow: data.monitor.flow,
            mapped: false,
            branch: 'verify',
            verification: { status: 422, ok: false, passed: false },
            cancelled: false,
            example: data.monitor.example,
            retries: 1,
            route: '/health',
            passed: false,
            transition: 'failed',
            notification: 'failed',
            attempts: [
              { status: 503, ok: false, passed: false },
              { status: 503, ok: false, passed: false },
            ],
          },
        ];
        const latest = data.monitor.history[0];
        if (latest)
          data.monitor.history.push({
            ...latest,
            at: 0,
            id: 'run-0',
            mapped: true,
            branch: 'pass',
            verification: null,
            passed: true,
            transition: 'recovered',
            notification: null,
            attempts: [{ status: 200, ok: true, passed: true }],
          });
      }
      if (action.action === 'pause') {
        data.monitor.nextAt = null;
        data.webhook = { state: 'captured', id: 'fixture', ok: true, at: 2 };
        waiting.resolve(envelope(structuredClone(data)));
      }
      return envelope(structuredClone(data));
    },
    'api cancel': (_, input) => {
      cancelled = JSON.parse(input ?? '');
      pending.resolve(envelope(structuredClone(data)));
      return envelope({ cancelled: true });
    },
  });
  await renderWithMesa(<LocalAutomation />, bridge);
  await click(button('Local automation'));
  await attached();
  expect(labelled('Monitor status')?.textContent).toContain('Monitor paused');
  expect(labelled('Monitor status')?.textContent).toContain('The scheduler is off');
  expect(document.body.textContent).toContain('GET /health');
  await click(tab('History'));
  await click(button('Go to monitor'));
  await click(button('Edit mock'));
  await fill(document.querySelector('textarea'), '{"ok":false,"secret":"invented-secret"}');
  await click(tab('Flow'));
  await choose(labelled('If false'), 'verify');
  await click(button('Save settings'));
  expect(actions.at(-1)).toEqual({
    action: 'configure',
    seconds: 60,
    retries: 1,
    route: '/health',
    example: { ok: false, failFirst: 0 },
    examples: [],
    keepRuns: 50,
    flow: { endpoint: '/health', map: 'ok', onTrue: 'pass', onFalse: 'verify', steps: [] },
  });
  await click(tab('Monitor'));
  await click(button('Start monitor'));
  expect(document.body.textContent).not.toContain('Inbox notification unconfirmed');
  await click(button('Inspect flow'));
  expect(document.body.textContent).toContain('Retry 1 / HTTP 503');
  expect(document.body.textContent).toContain('Local notification recorded / failed');
  await choose(labelled('Inspect run'), '1');
  expect(document.body.textContent).toContain(
    'Monitor recovered. Mesa could not confirm an Inbox notification.',
  );
  expect(document.body.textContent).not.toContain('Local notification recorded');
  await choose(labelled('Inspect run'), '-1');
  await click(tab('Monitor'));
  await click(button('Run now'));
  const run = actions.at(-1);
  await click(button('Cancel run'));
  expect(run).toMatchObject({ action: 'run', runId: expect.any(String) });
  expect(cancelled).toEqual({ runId: run && 'runId' in run ? run.runId : undefined });
  await click(tab('Webhook'));
  await click(button('Capture one webhook'));
  expect(button('Cancel capture')).toBeTruthy();
  await click(tab('Monitor'));
  expect(button('Pause')?.disabled).toBe(false);
  await click(button('Pause'));
  expect(button('Resume')).toBeTruthy();
  await click(tab('History'));
  expect(document.body.textContent).toContain('Sent ok = false / HTTP 422');
  await choose(labelled('Diagnosis agent'), 'antigravity');
  await click(button('Approve diagnosis'));
  expect(actions.at(-1)).toMatchObject({
    action: 'diagnose',
    agent: 'antigravity',
    approved: true,
    id: 'run-1',
  });
  expect(document.body.textContent).toContain('Antigravity CLI / mapping');
  await click(tab('Webhook'));
  expect(document.body.textContent).toContain('{"ok":true}');
  await click(button('Replay once'));
  expect(actions.at(-1)).toEqual({ action: 'replay', id: 'fixture' });
  expect(document.body.textContent).toContain('POST /verify / HTTP 200 / Passed');
  expect(actions.map((a) => a.action)).toEqual([
    'inspect',
    'configure',
    'resume',
    'run',
    'capture',
    'pause',
    'diagnose',
    'replay',
  ]);
});

test('automation run builds mapped calls, shows each value and unmatched traffic, and forgets', async () => {
  const actions: ApiAutomationAction[] = [];
  const data: ApiAutomation = {
    installed: true,
    webhook: null,
    notification: null,
    monitor: {
      flow: { endpoint: '/health', map: 'ok', onTrue: 'pass', onFalse: 'fail' },
      seconds: 60,
      retries: 0,
      route: '/health',
      example: { ok: true, failFirst: 0 },
      nextAt: Date.now() + 60000,
      missed: 0,
      requests: 0,
      unmatched: 0,
      history: [],
    },
  };
  const { bridge } = fakeBridge({
    'api automation': (_, stdin) => {
      const action: ApiAutomationAction = JSON.parse(stdin ?? '');
      actions.push(action);
      if (action.action === 'configure') {
        const { action: _name, ...settings } = action;
        // As Mesa saves it: the text is masked.
        const examples = [{ ...settings.examples?.[0], body: { id: 42, note: '[redacted]' } }];
        Object.assign(data.monitor, settings, { examples });
      }
      if (action.action === 'forget') data.monitor.history = [];
      if (action.action === 'run')
        data.monitor.history = [
          {
            id: 'run-1',
            at: 1,
            route: '/health',
            retries: 0,
            example: data.monitor.example,
            flow: data.monitor.flow,
            attempts: [{ status: 200, ok: true, passed: true }],
            mapped: true,
            branch: 'steps',
            verification: null,
            steps: [
              {
                method: 'POST',
                path: '/orders',
                input: 'true',
                status: 201,
                unmatched: false,
                value: '42',
                branch: 'next',
              },
              {
                method: 'GET',
                path: '/orders/42',
                input: '42',
                status: 404,
                unmatched: true,
                value: null,
                branch: null,
              },
            ],
            cancelled: false,
            passed: false,
            notification: null,
          },
        ];
      return envelope(structuredClone(data));
    },
  });
  await renderWithMesa(<LocalAutomation />, bridge);
  await click(button('Local automation'));
  await attached();
  await click(tab('Mock'));
  await click(button('Add example'));
  await choose(labelled('Example 1 method'), 'POST');
  await fill(labelled('Example 1 path') as HTMLInputElement, '/orders');
  await fill(labelled('Example 1 body') as HTMLTextAreaElement, '{');
  await click(button('Save settings'));
  expect(document.body.textContent).toContain('Example 1 needs a JSON body.');
  await fill(labelled('Example 1 body') as HTMLTextAreaElement, '{"id":42,"note":"private"}');
  await click(tab('Flow'));
  await choose(labelled('If true'), 'steps');
  await click(button('Add call'));
  await choose(labelled('Call 1 method'), 'POST');
  await fill(labelled('Call 1 path') as HTMLInputElement, '/orders');
  await fill(labelled('Call 1 JSON path') as HTMLInputElement, '/id');
  await click(button('Add call'));
  await fill(labelled('Call 2 path') as HTMLInputElement, '/orders/{value}');
  await fill(labelled('Call 2 expected value') as HTMLInputElement, 'paid');
  await choose(labelled('Call 2 mismatch'), 'again');
  await fill(labelled('Call 2 repeats') as HTMLInputElement, '3');
  await click(button('Save settings'));
  expect(actions.at(-1)).toMatchObject({
    action: 'configure',
    examples: [{ method: 'POST', path: '/orders', status: 200, body: { id: 42, note: 'private' } }],
    flow: {
      onTrue: 'steps',
      steps: [
        {
          method: 'POST',
          path: '/orders',
          map: '/id',
          equals: '',
          onTrue: 'next',
          onFalse: 'fail',
        },
        {
          method: 'GET',
          path: '/orders/{value}',
          map: '/status',
          equals: 'paid',
          onTrue: 'pass',
          onFalse: 'again',
          repeat: 3,
        },
      ],
    },
  });
  await click(tab('Mock'));
  expect((labelled('Example 1 body') as HTMLTextAreaElement).value).toContain('[redacted]');
  await click(tab('Monitor'));
  await click(button('Run now'));
  await click(tab('Mock'));
  expect(document.body.textContent).toContain('GET /orders/42');
  await click(tab('History'));
  expect(document.body.textContent).toContain('Input true / mapped 42 / next');
  expect(document.body.textContent).toContain('No mock example matches this call.');
  expect(document.body.textContent).toContain('call 2 HTTP 404 unmatched stopped');
  await click(button('Clear history'));
  expect(actions.at(-1)).toEqual({ action: 'forget' });
  expect(document.body.textContent).toContain('Start the monitor to inspect a run.');
});

test('automation run reports missed checks, pauses a running check and mends unmatched traffic', async () => {
  const actions: ApiAutomationAction[] = [];
  const running = deferred();
  const flow = { endpoint: '/health', map: 'ok', onTrue: 'steps', onFalse: 'fail' } as const;
  const example = { ok: true, failFirst: 0 };
  const data: ApiAutomation = {
    installed: true,
    webhook: null,
    notification: null,
    monitor: {
      flow: {
        ...flow,
        steps: [
          {
            method: 'GET',
            path: '/orders',
            map: '/status',
            equals: '',
            onTrue: 'pass',
            onFalse: 'fail',
          },
        ],
      },
      seconds: 60,
      retries: 0,
      route: '/health',
      example,
      nextAt: Date.now() + 60000,
      missed: 3,
      requests: 5,
      unmatched: 4,
      lastCompletedPassed: false,
      transitionAt: 0,
      history: [
        {
          id: 'run-1',
          at: 1,
          gap: { runs: 3, from: 0 },
          route: '/health',
          retries: 0,
          example,
          flow,
          attempts: [{ status: 200, ok: true, passed: true }],
          mapped: true,
          branch: 'steps',
          verification: null,
          steps: [
            {
              method: 'GET',
              path: '/orders',
              input: 'true',
              status: 404,
              unmatched: true,
              canAddExample: true,
              value: null,
              branch: null,
            },
            {
              method: 'GET',
              path: `${'/orders'.repeat(16)}/processing`,
              input: 'processing',
              status: 404,
              unmatched: true,
              canAddExample: false,
              value: null,
              branch: null,
            },
          ],
          diagnosis: {
            agent: 'codex',
            input: { statuses: [200], mapped: true, branch: 'steps', verification: null },
            output: 'example',
          },
          cancelled: false,
          passed: false,
          transition: null,
          notification: null,
        },
      ],
    },
  };
  for (const route of ['/ready', '/missing'] as const) {
    data.monitor.history.push({
      id: route,
      at: 0,
      route,
      retries: 0,
      example,
      flow,
      attempts: [{ status: 404, ok: null, passed: false }],
      mapped: null,
      branch: null,
      verification: null,
      cancelled: false,
      passed: false,
      transition: route === '/missing' ? 'failed' : null,
      notification: null,
    });
  }
  data.monitor.route = '/missing';
  const { bridge } = fakeBridge({
    'api automation': (_, stdin) => {
      const action: ApiAutomationAction = JSON.parse(stdin ?? '');
      actions.push(action);
      if (action.action === 'configure') data.monitor.route = action.route;
      if (action.action === 'forget') data.monitor.history = [];
      if (action.action === 'resume') {
        data.monitor.nextAt = Date.now() + 60000;
        data.monitor.lastCompletedPassed = true;
        data.monitor.transitionAt = 2;
        data.monitor.history = [
          {
            id: 'recovery',
            at: 2,
            route: '/health',
            retries: 0,
            example,
            flow: { ...flow, onTrue: 'pass' },
            attempts: [{ status: 200, ok: true, passed: true }],
            mapped: true,
            branch: 'pass',
            verification: null,
            cancelled: false,
            passed: true,
            transition: 'recovered',
            notification: null,
          },
        ];
      }
      if (action.action === 'run') return running.promise;
      if (action.action === 'pause') data.monitor.nextAt = null;
      return envelope(structuredClone(data));
    },
    'api cancel': () => {
      // The run ends with the monitor still active, as it read it before the pause.
      running.resolve(envelope(structuredClone(data)));
      return envelope({ cancelled: true });
    },
  });
  await renderWithMesa(<LocalAutomation />, bridge);
  await click(button('Local automation'));
  await attached();
  expect(document.body.textContent).toContain('Missed 3 checks from');
  expect(document.body.textContent).toContain('Failing since');
  await click(button('Run now'));
  expect(button('Pause')?.disabled).toBe(false);
  await click(button('Pause'));
  expect(actions.map((a) => a.action)).toEqual(['inspect', 'run', 'pause']);
  expect(button('Resume')).toBeTruthy();

  await click(button('Inspect flow'));
  expect(document.body.textContent).toContain('Missed checks');
  await click(button('Open Mock'));
  expect(document.body.textContent).toContain('This path cannot be saved as an example.');
  expect(labelled('Request /health instead of /ready')).toBeFalsy();
  await click(labelled('Request /health instead of /missing'));
  await click(labelled('Add example for GET /orders'));
  expect((labelled('Example 1 path') as HTMLInputElement).value).toBe('/orders');
  expect(labelled('Add example for GET /orders')).toBeFalsy();
  await click(button('Save settings'));
  expect(actions.at(-1)).toMatchObject({
    action: 'configure',
    route: '/health',
    examples: [{ method: 'GET', path: '/orders', status: 200, body: {} }],
  });
  await click(tab('History'));
  await click(button('Clear history'));
  await click(tab('Monitor'));
  expect(document.body.textContent).toContain('Failing since');
  expect(button('Resume')).toBeTruthy();
  expect(button('Inspect flow')).toBeFalsy();
  await click(button('Resume'));
  expect(document.body.textContent).toContain('Recovered');
  expect(document.body.textContent).toContain('Inbox notification unconfirmed');
});
