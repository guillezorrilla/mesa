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
  await click(tab('Mock'));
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
    flow: { endpoint: '/health', map: 'ok', onTrue: 'pass', onFalse: 'verify' },
  });
  await click(tab('Monitor'));
  await click(button('Start monitor'));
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
