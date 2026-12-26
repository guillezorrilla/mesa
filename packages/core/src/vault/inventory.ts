import type { VaultItem } from './item.js';

/** `mesa vault list`: the vault, how many items it lists, and the items. */
export type VaultInventory = { vault: string; total: number; items: VaultItem[] };
