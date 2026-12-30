import type { ApiPair } from '@mesa/core/browser';

export const headerLines = (rows: ApiPair[]) =>
  rows.map((row) => `${row.enabled ? '' : '// '}${row.key}: ${row.value}`).join('\n');

export function parseHeaders(text: string, previous: ApiPair[]) {
  const byName = new Map<string, ApiPair[]>();
  for (const row of previous) {
    const name = row.key.trim().toLowerCase();
    const group = byName.get(name) ?? [];
    group.push(row);
    byName.set(name, group);
  }
  const rows: ApiPair[] = [];
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    if (!line.trim()) continue;
    const enabled = !line.startsWith('//');
    const colon = line.indexOf(':');
    const key = line.slice(enabled ? 0 : 2, colon).trim();
    if (colon < 0 || !key || /\s/.test(key))
      return { error: `Check the header name and colon on line ${index + 1}.` };
    const value = line.slice(colon + 1).replace(/^ /, '');
    const group = byName.get(key.toLowerCase());
    const match = group?.findIndex((row) => row.value === value) ?? -1;
    const original = group?.splice(Math.max(0, match), 1)[0];
    rows.push({ key, value, enabled, description: original?.description ?? '' });
  }
  return { rows };
}
