import { expect, test } from 'vitest';
import { prettyJson } from '../prettyJson';

test('formatting a request preserves template tokens, duplicate keys, escapes and large IDs', () => {
  const source = String.raw`{"id":99999999999999999999,"id":{{ order-id }},"name":"a\": {{ name }}","flags":[true,{}]}`;
  const result = prettyJson(source, true);
  expect(result).toBe(String.raw`{
  "id": 99999999999999999999,
  "id": {{ order-id }},
  "name": "a\": {{ name }}",
  "flags": [
    true,
    {}
  ]
}`);
  expect(prettyJson(source)).toBeUndefined();
  expect(prettyJson('{"id":{{id}},}', true)).toBeUndefined();
});
