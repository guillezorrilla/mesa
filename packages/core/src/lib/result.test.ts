import { expect, test } from 'vitest';
import { fail, MesaError, toFail } from './result.js';

test('fail carries code, message, and optional details', () => {
  expect(fail('usage', 'bad')).toEqual({ ok: false, error: { code: 'usage', message: 'bad' } });
  expect(JSON.stringify(fail('usage', 'bad'))).toBe(
    '{"ok":false,"error":{"code":"usage","message":"bad"}}',
  );
  expect(fail('not_found', 'gone', { id: 'x' }).error.details).toEqual({ id: 'x' });
});

test('toFail keeps a MesaError code and maps anything else to internal', () => {
  expect(toFail(new MesaError('tmux_unavailable', 'no tmux')).error).toEqual({
    code: 'tmux_unavailable',
    message: 'no tmux',
  });
  expect(toFail(new Error('boom')).error).toEqual({ code: 'internal', message: 'boom' });
  expect(toFail('text').error.code).toBe('internal');
});
