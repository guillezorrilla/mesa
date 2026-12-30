import type { ApiBodyDraft, ApiRequest } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import { draftFor, withBody } from './body/bodyDraft';
import { generatedHeaders } from './pairs/generatedHeaders';
import { parseParams, queryParams, withParams, withUrl } from './queryParams';
import { initialSettings } from './settings';

const request: ApiRequest = {
  id: 'r',
  name: 'Checkout',
  folder: '',
  description: '',
  method: 'POST',
  url: 'https://example.invalid/#here',
  headers: [],
  settings: { ...initialSettings, noCache: true },
  body: '{"id":9007199254740993,"id":{{order-id}}}',
};

test('request editor keeps descriptions when a repeated value temporarily matches its neighbour', () => {
  const rows = parseParams(['tag=a', '#tag=off', 'tag=', 't%61g=%2B']).map((row, i) => ({
    ...row,
    description: String(i),
  }));
  const edited = withUrl(
    withParams(request, rows),
    'https://example.invalid/?tag=&tag=&t%61g=%2B#here',
  );
  expect(queryParams(edited)).toEqual([{ ...rows[0], part: 'tag=' }, ...rows.slice(1)]);
  const bulk = parseParams(['tag=', '#tag=off', 'tag=', 't%61g=%2B'], rows);
  expect(bulk).toEqual(queryParams(edited));
  expect(withParams(edited, bulk).url).toBe(edited.url);
});

test('request editor keeps descriptions in order when moving a duplicate group', () => {
  const rows = parseParams(['tag=a', 'tag=a', 'page=1']).map((row, i) => ({
    ...row,
    description: String(i),
  }));
  const expected = [rows[2], rows[0], rows[1]];
  expect(parseParams(['page=1', 'tag=a', 'tag=a'], rows)).toEqual(expected);
  const edited = withUrl(withParams(request, rows), 'https://example.invalid/?page=1&tag=a&tag=a');
  expect(queryParams(edited)).toEqual(expected);
});

test('request editor round trips body drafts and generates only active headers', () => {
  let current = request;
  function change(mode: ApiBodyDraft['mode'], edits: Partial<ApiBodyDraft> = {}) {
    current = withBody(current, { ...draftFor(current), mode, ...edits });
    return current.body;
  }
  const multipart = [{ key: 'image', value: 'a.bin', file: true, enabled: true, description: '' }];
  change('form-data', { multipart });
  change('binary', { file: 'b.bin' });
  change('x-www-form-urlencoded', { form: parseParams(['tag=a%20b', '#tag=off', 'tag=']) });
  const query = 'query { shop { id } }';
  const variables = '{"id":9007199254740993}';
  change('GraphQL', { query, variables });
  expect(change('none')).toBe('');
  expect(current.headers).toEqual([]);
  expect(generatedHeaders(current)).toContainEqual({
    key: 'Cache-Control',
    value: 'no-cache',
    source: 'Settings',
    state: '',
  });
  expect(change('GraphQL')).toBe(`{"query":"${query}","variables":${variables}}`);
  expect(change('binary')).toBe('');
  expect(current.bodyDraft?.file).toBe('b.bin');
  expect(change('form-data')).toBe('');
  expect(current.bodyDraft?.multipart).toEqual(multipart);
  expect(change('x-www-form-urlencoded')).toBe('tag=a%20b&tag=');
  expect(change('raw')).toBe(request.body);
  expect(current.headers.map((row) => row.value)).toEqual(['application/json']);
});
