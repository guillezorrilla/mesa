// The vault's layout (CONTEXT.md, Vault; ADR-0006): the one module that knows its names.

/** The names at a vault's top, as Mesa lays them out, and Mesa's own folder (the vault lock). */
export const MAP_PATH = 'map.canvas';

export const VAULT = {
  log: 'log.md',
  map: MAP_PATH,
  agents: 'AGENTS.md',
  index: 'index.md',
  raw: 'raw',
  wiki: 'wiki',
  projects: 'projects',
  receipts: 'receipts',
  daily: 'daily',
  receiptsBase: 'receipts.base',
  sessionsBase: 'sessions.base',
  mesa: '.mesa',
} as const;

/** The folders Mesa lays out at the vault's top, in creation order. */
export const VAULT_FOLDERS = [
  VAULT.raw,
  VAULT.wiki,
  VAULT.projects,
  VAULT.receipts,
  VAULT.daily,
] as const;

/** The folder of an imported item's snapshots, one file per fetch (CONTEXT.md, Import). */
export const snapshotFolder = (source: string, id: string) => `${VAULT.raw}/${source}/${id}`;

/** Where an investigation of an item saves its report (CONTEXT.md, Ticket start). */
export const investigationPath = (project: string, key: string) =>
  `${VAULT.projects}/${project}/investigations/${key}.md`;
