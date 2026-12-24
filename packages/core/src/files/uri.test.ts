import { expect, test } from 'vitest';
import { parseFileUri } from './uri.js';

test('the link of mesa files open names its file, folder, line and profile', () => {
  expect(
    parseFileUri(
      'mesa://file/lantern-cove/docs%2Ftide%20times.md?checkout=%2Fw%2Freef&profile=coast&line=12',
    ),
  ).toEqual({
    project: 'lantern-cove',
    path: 'docs/tide times.md',
    checkout: '/w/reef',
    line: 12,
    profile: 'coast',
  });
  expect(parseFileUri('mesa://file/lantern-cove/a.md')).toEqual({
    project: 'lantern-cove',
    path: 'a.md',
  });
});

test.each([
  'mesa://file/lantern-cove',
  'mesa://file/lantern-cove/docs/a.md',
  'mesa://file//a.md',
  'mesa://file/lantern-cove/a.md?line=0',
  'mesa://file/lantern-cove/a.md?line=2&line=3',
  'mesa://file/lantern-cove/a.md?in=external',
  'mesa://file/lantern-cove/a%00.md',
  'mesa://session/aaaaaaaa',
])('a malformed or other link names no file: %s', (uri) => {
  expect(parseFileUri(uri)).toBeNull();
});
