import { VAULT_FOLDERS } from './layout.js';
import type { OutOfScope } from './scope.js';

// What one vault item is (CONTEXT.md, Vault inventory): its kind, category, and project, from its
// path and frontmatter alone. Pure, so the app reads the same rules through @mesa/core/browser.

export const VAULT_KINDS = ['markdown', 'canvas', 'base', 'attachment', 'other'] as const;
export type VaultKind = (typeof VAULT_KINDS)[number];

export const VAULT_CATEGORIES = [...VAULT_FOLDERS, 'index', 'log', 'agents', 'user'] as const;
export type VaultCategory = (typeof VAULT_CATEGORIES)[number];

/**
 * Why an item is listed but cannot be read: out of the vault's scope, a link to a folder (whose
 * items are listed where they are), or a folder or file the system does not let Mesa open.
 */
export type Unavailable = OutOfScope | 'a folder link' | 'unreadable';

export type VaultItem = {
  /** Vault-relative, `/`-separated. */
  path: string;
  kind: VaultKind;
  category: VaultCategory;
  project?: string;
  /** Bytes. */
  size: number;
  /** ISO time of its last change. */
  modified: string;
  /** The path of the decision that replaced this one. */
  supersededBy?: string;
  hasCitations?: boolean;
  unavailable?: Unavailable;
};

/** `type` is a kind or a category. */
export type VaultFilter = { project?: string; type?: string };

/** Whether `item` is of the filter's project, and of its type (its kind or its category). */
export const matchesVaultFilter = (item: VaultItem, { project, type }: VaultFilter) =>
  (project === undefined || item.project === project) &&
  (type === undefined || item.kind === type || item.category === type);
