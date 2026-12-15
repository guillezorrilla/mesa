export type VaultChoices = { vaults: { path: string; name: string }[]; suggested: string };

export type Opened = { opened: true; method: 'uri' | 'cli'; target: string };

/**
 * The `details` of the not_found `openInObsidian` throws for a vault Obsidian has not added, and
 * whether Obsidian is installed at all.
 */
export type UnknownVault = { unknownVault: true; vault: string; installed: boolean };
