import type { ApiPair } from '@mesa/core/browser';

type Source = { name: string; variables: ApiPair[] };
type Kind = 'collection' | 'environment';
export type VariableScope = {
  collection: Source;
  environment?: Source;
  change: (kind: Kind, variables: ApiPair[]) => void;
  jump: (kind: Kind) => void;
};

// Match the sender's last enabled row, including an empty override.
export function resolveVariable(scope: VariableScope, key: string) {
  const sources = [];
  for (const kind of ['environment', 'collection'] as const) {
    const source = scope[kind];
    if (!source) continue;
    for (let index = source.variables.length - 1; index >= 0; index--) {
      const row = source.variables[index];
      if (row?.enabled && row.key.trim() === key) {
        sources.push({ kind, source, row, index });
        break;
      }
    }
  }
  return sources;
}
