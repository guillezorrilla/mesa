import type { ApiPair } from '@mesa/core/browser';

// Keep the template, fragment and any untouched query fields byte-for-byte.
export function queryParams(url: string) {
  const hash = url.indexOf('#');
  const path = hash < 0 ? url : url.slice(0, hash);
  const at = path.indexOf('?');
  const query = at < 0 ? '' : path.slice(at + 1);
  const parts = query ? query.split('&') : [];
  const rows = parts.map((part) => {
    const [key = '', value = ''] = new URLSearchParams(`?${part}`).entries().next().value ?? [];
    return { key, value, description: '', enabled: true };
  });
  function withParts(fields: string[]) {
    const base = at < 0 ? path : path.slice(0, at);
    return base + (fields.length ? `?${fields.join('&')}` : '') + url.slice(path.length);
  }
  function replace(next: ApiPair[]) {
    const source = new Map(rows.map((row, i) => [row, parts[i]]));
    const params = next.map((row) => {
      const original = source.get(row);
      if (original !== undefined) return original;
      return new URLSearchParams([[row.key, row.value]])
        .toString()
        .replaceAll('%7B', '{')
        .replaceAll('%7D', '}');
    });
    return withParts(params);
  }
  return { rows, replace, parts, withParts };
}
