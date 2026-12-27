import { expect, test } from 'vitest';
import { keepLast } from '../mac/tryCall';
import { afterReload, type FileRead } from './fileReload';

test('a conflict reload keeps the editor through a failed read until a fresh answer arrives', async () => {
  const file = { text: 'original', revision: 'one' };
  const original = Promise.resolve({ result: { kind: 'text' as const, ...file } });
  const pending = { file, reloadFrom: original };
  expect(afterReload(pending, original, await original)).toBe(pending);

  const failed = keepLast<FileRead>({ error: 'offline' }, original);
  expect((await failed).result).toBe((await original).result);
  const kept = afterReload(pending, failed, await failed);
  expect(kept).toEqual({ file, error: 'offline' });

  const fresh = Promise.resolve({
    result: { kind: 'text' as const, text: 'changed', revision: 'two' },
  });
  expect(afterReload({ file, reloadFrom: failed }, fresh, await fresh)).toBeUndefined();
});
