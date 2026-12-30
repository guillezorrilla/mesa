import type { ApiPreset, ApiRequest } from '@mesa/core/browser';

import { decodePair, queryParams, withParams } from '../queryParams';

function headers(name: string, pairs: Record<string, string>): ApiPreset {
  return {
    name,
    kind: 'headers',
    rows: Object.entries(pairs).map(([key, value]) => ({
      key,
      value,
      description: '',
      enabled: true,
    })),
  };
}
function params(name: string, parts: string[]): ApiPreset {
  return {
    name,
    kind: 'params',
    rows: parts.map((part) => ({ part, description: '', enabled: true })),
  };
}
export const defaults = [
  headers('JSON API', { 'Content-Type': 'application/json', Accept: 'application/json' }),
  headers('No cache', { 'Cache-Control': 'no-cache' }),
  headers('Trace request', { 'X-Request-ID': '{{requestId}}' }),
  params('Pagination', ['page=1', 'limit=25']),
  params('Sorting', ['sort=name', 'order=asc']),
];

export function currentPreset(
  request: ApiRequest,
  kind: ApiPreset['kind'],
  name: string,
): ApiPreset {
  if (kind === 'params')
    return { name, kind, rows: queryParams(request).filter((row) => row.enabled) };
  return {
    name,
    kind,
    rows: request.headers.filter((row) => row.enabled && row.key.trim()),
  };
}
export function applyPreset(request: ApiRequest, preset: ApiPreset): ApiRequest {
  if (preset.kind === 'params') {
    const rows = queryParams(request);
    const existing = new Set(rows.map((row) => decodePair(row).key));
    return withParams(request, [
      ...rows,
      ...preset.rows.filter((row) => !existing.has(decodePair(row).key)),
    ]);
  }
  const existing = new Set(request.headers.map((row) => row.key.trim().toLowerCase()));
  return {
    ...request,
    headers: [
      ...request.headers,
      ...preset.rows.filter((row) => !existing.has(row.key.trim().toLowerCase())),
    ],
  };
}
