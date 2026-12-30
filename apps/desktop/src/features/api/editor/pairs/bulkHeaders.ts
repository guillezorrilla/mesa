import type { ApiPair } from '@mesa/core/browser';
import { descriptions } from './descriptions';

export const headerLines = (rows: ApiPair[]) =>
  rows.map((row) => `${row.enabled ? '' : '// '}${row.key}: ${row.value}`).join('\n');

export function parseHeaders(text: string, previous: ApiPair[]) {
  const rows: ApiPair[] = [];
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    if (!line.trim()) continue;
    const enabled = !line.startsWith('//');
    const colon = line.indexOf(':');
    const key = line.slice(enabled ? 0 : 2, colon).trim();
    if (colon < 0 || !key || /\s/.test(key))
      return { error: `Check the header name and colon on line ${index + 1}.` };
    const value = line.slice(colon + 1).replace(/^ /, '');
    rows.push({ key, value, enabled, description: '' });
  }
  const name = (row: ApiPair) => row.key.trim().toLowerCase();
  return {
    rows: descriptions(previous, rows, name, (row) => JSON.stringify([name(row), row.value])),
  };
}
