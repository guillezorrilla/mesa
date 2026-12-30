import type { ApiSettings } from '@mesa/core/browser';

export const initialSettings: ApiSettings = {
  timeoutMs: 30000,
  verifyTls: true,
  followRedirects: false,
  maxRedirects: 10,
  httpVersion: 'Auto',
};

// Requests stay self-contained for the CLI. Preserve values that differ from the prior defaults.
export function applyDefaults(settings: ApiSettings, previous: ApiSettings, next: ApiSettings) {
  const keys = new Set([...Object.keys(previous), ...Object.keys(next)] as (keyof ApiSettings)[]);
  const changed = [...keys].filter(
    (key) =>
      (settings[key] ?? false) === (previous[key] ?? false) &&
      (previous[key] ?? false) !== (next[key] ?? false),
  );
  return changed.length
    ? { ...settings, ...Object.fromEntries(changed.map((key) => [key, next[key]])) }
    : settings;
}
