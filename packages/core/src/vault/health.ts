export type VaultHealthKind =
  | 'broken-link'
  | 'ambiguous-link'
  | 'orphan-note'
  | 'missing-project'
  | 'invalid-frontmatter'
  | 'stale-index'
  | 'unavailable-item';

export type VaultHealthFinding = {
  kind: VaultHealthKind;
  path: string;
  line?: number;
  column?: number;
  target?: string;
  candidates?: string[];
  message: string;
};

export type VaultHealth = {
  vault: string;
  checked: number;
  findings: VaultHealthFinding[];
  limitations: string[];
};
