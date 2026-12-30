import { expect, test } from 'vitest';
import { headerLines, parseHeaders } from './bulkHeaders';

test('request editor preserves repeated and disabled headers with their descriptions', () => {
  const rows = [
    { key: 'X-Trace', value: 'https://example.invalid:8080', description: 'first', enabled: false },
    { key: 'X-Trace', value: '', description: 'second', enabled: true },
    { key: 'X-Key', value: '{{key}}', description: 'API key authorization', enabled: true },
  ];
  const text = headerLines(rows);
  expect(parseHeaders(text, rows).rows).toEqual(rows);
  expect(parseHeaders(text.replace('{{key}}', '{{other}}'), rows).rows?.[2]).toEqual({
    ...rows[2],
    value: '{{other}}',
  });
  expect(parseHeaders(`${text}\nbad header`, rows).error).toContain('line 4');
});
