import { expect, test } from 'vitest';
import type { DiffFile } from '../diffFiles';
import { nextStop, stopAt, stopsOf } from './diffPlace';

const file = (key: string, changes: number) => ({ key, changes }) as DiffFile;

test('next and previous go through the changes of every file, a file with no lines being one', () => {
  const stops = stopsOf([file('a', 2), file('logo.png', 0), file('b', 1)]);
  expect(stops).toHaveLength(4);
  expect(nextStop(stops, undefined, 1)).toEqual({ key: 'a', change: 0 });
  expect(nextStop(stops, { key: 'a', change: 1 }, 1)).toEqual({ key: 'logo.png' });
  expect(nextStop(stops, { key: 'b' }, 1)).toEqual({ key: 'b', change: 0 });
  expect(nextStop(stops, { key: 'b' }, -1)).toEqual({ key: 'logo.png' });
  expect(nextStop(stops, { key: 'b', change: 0 }, 1)).toBeUndefined();
  expect(stopAt(stops, { key: 'b', change: 0 })).toBe(3);
});
