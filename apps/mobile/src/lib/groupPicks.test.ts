import { expect, test } from 'vitest';
import { groupPicks } from './groupPicks';

test('folding a search hit lasts for that filter only and keeps the normal choice', () => {
  const search = { query: 'harbour', unreadOnly: false };
  const folded = {
    ...groupPicks(search),
    normal: new Map([[':c', true]]),
    found: new Map([[':c', false]]),
  };
  expect(groupPicks({ ...search }, folded).found.get(':c')).toBe(false);
  const cleared = groupPicks({ query: '', unreadOnly: false }, folded);
  expect(cleared.normal.get(':c')).toBe(true);
  expect(groupPicks(search, cleared).found.size).toBe(0);
  expect(groupPicks({ ...search, query: 'buoy' }, folded).found.size).toBe(0);
  expect(groupPicks({ ...search, unreadOnly: true }, folded).found.size).toBe(0);
});
