import type { ApiRequest } from '@mesa/core/browser';
import { isAuth } from '../AuthorizationPanel';
import { mediaType } from '../body/bodyDraft';

export function generatedHeaders(request: ApiRequest) {
  const rows = request.headers.filter((row) => row.enabled);
  const names = new Set(rows.map((row) => row.key.trim().toLowerCase()));
  let host = 'From URL';
  try {
    host = new URL(request.url).host || host;
  } catch {
    /* Template resolved at send time. */
  }
  const generated = [
    { key: 'Host', value: host, source: 'From URL' },
    { key: 'User-Agent', value: 'curl', source: 'Generated' },
    { key: 'Accept', value: '*/*', source: 'Generated' },
  ];
  if (request.body)
    generated.push({
      key: 'Content-Length',
      value: request.body.includes('{{')
        ? 'Calculated on send'
        : String(new TextEncoder().encode(request.body).length),
      source: 'Body',
    });
  const type = request.bodyDraft && mediaType(request.bodyDraft);
  if (type || request.body)
    generated.push({
      key: 'Content-Type',
      value: type || 'application/x-www-form-urlencoded',
      source: 'Body',
    });
  const visible = generated.map((row) => {
    const override = names.has(row.key.toLowerCase());
    const reserved = ['Host', 'Content-Length'].includes(row.key);
    return { ...row, state: override ? (reserved ? 'Reserved' : 'Overridden') : '' };
  });
  for (const row of rows.filter(isAuth))
    visible.push({ key: row.key, value: '••••••', source: 'Authorization', state: '' });
  return visible;
}
