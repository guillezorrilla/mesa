import { expect, test } from 'vitest';
import { mapSession } from './map.js';

test('saved namespaces reject malformed session ids and project encodings without guessing targets', () => {
  const group = {
    id: 'project:coast%20%23',
    type: 'group' as const,
    label: 'Coast',
    x: 0,
    y: 0,
    width: 100,
    height: 100,
  };
  const node = {
    id: 'session:coast%20%23:aaaaaaaa',
    type: 'file' as const,
    file: 'wiki/exact #note.md',
    x: 1,
    y: 2,
    width: 50,
    height: 50,
  };
  expect(mapSession(node)).toEqual({
    project: 'coast #',
    id: 'aaaaaaaa',
    label: 'aaaaaaaa',
    summary: 'wiki/exact #note.md',
  });
  expect(mapSession(group)).toBeNull();
  for (const id of [
    'session:coast%20%23:bad',
    'session:coast%20%23:aaaaaaaa:extra',
    'session:%zz:aaaaaaaa',
    'personal:aaaaaaaa',
  ]) {
    expect(mapSession({ ...node, id })).toBeNull();
  }
});
