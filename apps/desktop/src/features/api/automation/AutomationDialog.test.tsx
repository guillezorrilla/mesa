// @vitest-environment happy-dom
import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  click,
  envelope,
  fakeBridge,
  fill,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { LocalAutomation } from './LocalAutomation';

test('automation run uses only the sanitized loopback example, shows retries and pauses', async () => {
  const actions: ApiAutomationAction[] = [];
  const data: ApiAutomation = {
    installed: false,
    notification: null,
    monitor: {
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
      if (action.action === 'configure') data.monitor.example = action.example;
      if (action.action === 'resume') {
        data.monitor.nextAt = Date.now() + 60000;
        data.notification = 'failed';
        data.monitor.history = [
          {
            at: 1,
            example: data.monitor.example,
            retries: 1,
            route: '/health',
            passed: false,
            notification: 'failed',
            attempts: [
              { status: 503, ok: false, passed: false },
              { status: 503, ok: false, passed: false },
            ],
          },
        ];
      }
      if (action.action === 'pause') {
        data.notification = null;
        data.monitor.nextAt = null;
      }
      return envelope(structuredClone(data));
    },
  });
  await renderWithMesa(<LocalAutomation />, bridge);
  await click(button('Local automation'));
  await attached();
  await click(tab('Mock'));
  await fill(document.querySelector('textarea'), '{"ok":false,"secret":"invented-secret"}');
  await click(button('Save settings'));
  expect(actions.at(-1)).toEqual({
    action: 'configure',
    seconds: 60,
    retries: 1,
    route: '/health',
    example: { ok: false, failFirst: 0 },
  });
  await click(tab('Monitor'));
  await click(button('Start monitor'));
  await click(button('Inspect flow'));
  expect(document.body.textContent).toContain('Retry 1 / HTTP 503');
  expect(document.body.textContent).toContain('Local notification recorded / failed');
  await click(tab('Monitor'));
  await click(button('Pause'));
  expect(button('Resume')).toBeTruthy();
  expect(actions.map((a) => a.action)).toEqual(['inspect', 'configure', 'resume', 'pause']);
});
