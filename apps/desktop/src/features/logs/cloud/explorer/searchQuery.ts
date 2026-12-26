import { CLOUD_SEVERITIES, quoted } from '@mesa/core/browser';
import type { CloudFilters } from '@/lib/client/projects/logs';

export const searchScope = ({ env, services, projects, since, all }: CloudFilters) => ({
  env,
  services,
  projects,
  since,
  all,
});

/** Structured controls form a prefix. Group the free-form expression to preserve its precedence. */
export function searchQuery({ severity, text, filter }: CloudFilters) {
  const prefix = [severity && `severity>=${severity.toUpperCase()}`, text && quoted(text)]
    .filter(Boolean)
    .join('\nAND ');
  if (!prefix) return filter ?? '';
  return filter ? `${prefix}\nAND (${filter})` : prefix;
}

/** Only lift the controls' exact syntax back out. Other Logging expressions stay intact. */
export function editedSearch(query: string, previous?: string): CloudFilters {
  const raw = query.trim();
  const [head, ...rest] = raw.split('\nAND ');
  const severity = CLOUD_SEVERITIES.find((level) => head === `severity>=${level.toUpperCase()}`);
  if (!severity) rest.unshift(head ?? '');
  const literal = /^"((?:[^"\\]|\\["\\])*)"$/.exec(rest[0] ?? '')?.[1];
  if (literal) rest.shift();
  const text = literal?.replace(/\\(["\\])/g, '$1') || undefined;
  const remaining = rest.join('\nAND ');
  if (
    (severity || text) &&
    (!remaining || (remaining.startsWith('(') && remaining.endsWith(')')))
  ) {
    return {
      severity,
      text,
      filter: remaining === `(${previous})` && previous ? previous : remaining || undefined,
    };
  }
  return { severity: undefined, text: undefined, filter: raw || undefined };
}
