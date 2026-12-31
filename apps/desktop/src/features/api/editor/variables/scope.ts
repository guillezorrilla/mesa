import type { ApiPair } from '@mesa/core/browser';

type Source = { name: string; variables: ApiPair[] };
type Kind = 'collection' | 'environment';
export type VariableScope = {
  collection: Source & { id: string };
  environment?: Source;
  change: (kind: Kind, variables: ApiPair[]) => void;
  jump: (kind: Kind) => void;
};

/** The variable a text names and nothing else, as in `{{token}}`. */
export const referenceIn = (text: string) =>
  /^\{\{([^{}]+)\}\}$/.exec(text.trim())?.[1]?.trim() || undefined;

export function needsValue(value?: string) {
  return !value?.trim();
}

// An empty override still wins, so the sender prompts instead of falling back.
export function effectiveVariables(rows: ApiPair[]) {
  const entries = new Map<string, { row: ApiPair; index: number }>();
  rows.forEach((row, index) => {
    const key = row.key.trim();
    if (row.enabled && key) entries.set(key, { row, index });
  });
  return entries;
}

export function resolveVariable(scope: VariableScope, key: string) {
  const sources = [];
  for (const kind of ['environment', 'collection'] as const) {
    const source = scope[kind];
    if (!source) continue;
    const entry = effectiveVariables(source.variables).get(key);
    if (entry) sources.push({ kind, source, ...entry });
  }
  return sources;
}
