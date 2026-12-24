import { expect, test } from 'vitest';
import type { DiffFile } from '../diffFiles';
import { lastPassed, nextStop, stopAt, stopsOf } from './diffPlace';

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

test('from a folded file the steps go on to the files around it, not to the start', () => {
  const stops = stopsOf([file('a', 1), file('b', 2), file('d', 1)]);
  const order = ['a', 'b', 'c', 'd'];
  expect(nextStop(stops, { key: 'c', change: 0 }, 1, order)).toEqual({ key: 'd', change: 0 });
  expect(nextStop(stops, { key: 'c' }, -1, order)).toEqual({ key: 'b', change: 1 });
  expect(nextStop(stopsOf([file('a', 1)]), { key: 'c' }, 1, order)).toBeUndefined();
});

test('the last item passed is found by asking few of them', () => {
  const items = Array.from({ length: 5000 }, (_, i) => i);
  let asked = 0;
  const upTo = (most: number) =>
    lastPassed(items, (item) => {
      asked++;
      return item <= most;
    });
  expect([upTo(-1), upTo(0), upTo(1234), upTo(9999)]).toEqual([undefined, 0, 1234, 4999]);
  expect(asked).toBeLessThan(60);
});
