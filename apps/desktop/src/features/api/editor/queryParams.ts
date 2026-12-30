import type { ApiEncodedPair, ApiPair, ApiRequest } from '@mesa/core/browser';
import { descriptions } from './pairs/descriptions';

export function decodePair(row: ApiEncodedPair) {
  const [key = '', value = ''] = new URLSearchParams(`?${row.part}`).entries().next().value ?? [];
  return { ...row, key, value };
}

// A variable's name stays as typed, unless it would split the pair.
function escapeField(value: string) {
  return value
    .split(/(\{\{[^{}&=#+%]*\}\})/)
    .map((part, i) =>
      i % 2
        ? part
        : new URLSearchParams([['', part]])
            .toString()
            .slice(1)
            .replaceAll('%7B', '{')
            .replaceAll('%7D', '}'),
    )
    .join('');
}

// A cell edit must leave even the other half of the same pair byte-for-byte intact.
export function encodePair(row: ApiPair & { part?: string }): ApiEncodedPair {
  const { key, value, enabled, description, part } = row;
  if (part === undefined)
    return { part: `${escapeField(key)}=${escapeField(value)}`, enabled, description };
  const original = decodePair({ part, enabled, description });
  const at = part.indexOf('=');
  const name = key === original.key ? part.slice(0, at < 0 ? part.length : at) : escapeField(key);
  const suffix =
    value === original.value ? (at < 0 ? '' : part.slice(at)) : `=${escapeField(value)}`;
  return { part: name + suffix, enabled, description };
}

export function parseParams(parts: string[], previous: ApiEncodedPair[] = []) {
  const rows = parts.map((line) => ({
    part: line.replace(/^#/, ''),
    enabled: !line.startsWith('#'),
    description: '',
  }));
  if (!previous.length) return rows;
  return descriptions(
    previous,
    rows,
    (row) => decodePair(row).key,
    (row) => row.part,
  );
}

export function encoded(rows: ApiEncodedPair[]) {
  return rows
    .filter((row) => row.enabled)
    .map((row) => row.part)
    .join('&');
}

function split(url: string) {
  const hash = url.indexOf('#');
  const path = hash < 0 ? url : url.slice(0, hash);
  const at = path.indexOf('?');
  return {
    base: at < 0 ? path : path.slice(0, at),
    query: at < 0 ? '' : path.slice(at + 1),
    fragment: url.slice(path.length),
  };
}

export function queryParams(request: ApiRequest) {
  const { query } = split(request.url);
  const previous = request.params ?? [];
  if (previous.length && encoded(previous) === query) return previous;
  const active = parseParams(
    query ? query.split('&') : [],
    previous.filter((row) => row.enabled),
  );
  const rows: ApiEncodedPair[] = [];
  let index = 0;
  for (const row of previous) {
    if (!row.enabled) rows.push(row);
    else {
      const current = active[index++];
      if (current) rows.push(current);
    }
  }
  return rows.concat(active.slice(index));
}

export function withParams(request: ApiRequest, rows: ApiEncodedPair[]) {
  const { base, fragment } = split(request.url);
  const url = base + (rows.some((row) => row.enabled) ? `?${encoded(rows)}` : '') + fragment;
  return {
    ...request,
    url,
    params: rows.some((row) => !row.enabled || row.description || !row.part) ? rows : undefined,
  };
}

export function withUrl(request: ApiRequest, url: string) {
  const next = { ...request, url };
  if (!request.params) return next;
  return { ...next, params: queryParams(next) };
}
