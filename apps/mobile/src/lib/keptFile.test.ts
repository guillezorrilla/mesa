import { memoryFiles } from '@mesa/core/testing';
import { expect, test } from 'vitest';
import { keptFile } from './keptFile';

test('a value is read back from its file, one over the limit leaves none, and remove empties it', () => {
  const files = memoryFiles();
  const open = () => keptFile<string>(files.open('a.json'), (text) => JSON.parse(text), '', 10);
  open().set('one');
  expect(open().get()).toBe('one');
  open().set('ééééé');
  expect(files.names()).toEqual([]);

  const kept = open();
  kept.set('two');
  const seen: string[] = [];
  kept.subscribe(() => seen.push(kept.get()));
  kept.remove();
  expect(seen).toEqual(['']);
  expect(files.names()).toEqual([]);
});
