import type {
  BasesWritten,
  DailyResult,
  MapSaved,
  Opened,
  ProjectContext,
  ReceiptEntry,
  VaultChoices,
  VaultHealth,
  VaultInventory,
  VaultMoved,
  VaultRead,
  VaultSearch,
  VaultStatus,
  VaultTidy,
} from '@mesa/core';
import { command, commandWith, type Recorded } from '../spec';

/** Vault commands, with the notes Mesa writes there: the daily note, the log, the map, receipts. */
export const vaultCommands = {
  'map.update': commandWith<{ all?: boolean }, MapSaved>(({ all }) => [
    'map',
    ...(all ? ['--all'] : []),
  ]),
  'log.add': commandWith<{ text: string }, { entry: string; daily: string }>(({ text }) => [
    'log',
    '--',
    text,
  ]),
  'receipts.list': commandWith<
    { project?: string; session?: string; kind: 'decision' | 'guardrail' | 'vault-change' },
    ReceiptEntry[]
  >(({ project, session, kind }) => [
    'receipts',
    '--kind',
    kind,
    ...(project ? ['--project', project] : []),
    ...(session ? ['--session', session] : []),
  ]),
  'daily.build': commandWith<{ date: string }, DailyResult>(({ date }) => [
    'daily',
    '--date',
    date,
  ]),
  'vault.context': commandWith<{ project: string }, ProjectContext>(({ project }) => [
    'vault',
    'context',
    '--',
    project,
  ]),
  'vault.list': command<VaultInventory>('vault', 'list'),
  'vault.health': command<VaultHealth>('vault', 'health'),
  'vault.tidy': commandWith<{ project: string; reviewsOnly?: boolean }, VaultTidy>(
    ({ project, reviewsOnly }) => [
      'vault',
      'tidy',
      ...(reviewsOnly ? ['--reviews-only'] : []),
      ...(project ? ['--project', project] : []),
    ],
  ),
  'vault.cite': commandWith<
    { path: string; snapshot: string; paragraph: number; fingerprint: string; version: string },
    Recorded<{ target: string }>
  >(({ path, snapshot, paragraph, fingerprint, version }) => [
    'vault',
    'cite',
    '--decision-version',
    version,
    '--fingerprint',
    fingerprint,
    '--',
    path,
    snapshot,
    String(paragraph),
  ]),
  'vault.review': commandWith<
    { id: string; action: 'confirm' | 'dismiss' | 'supersede'; by?: string },
    Recorded<{ decision: string }>
  >(({ id, action, by }) => ['vault', 'review', ...(by ? ['--by', by] : []), '--', id, action]),
  'vault.replace': commandWith<
    {
      id: string;
      project: string;
      path: string;
      title: string;
      decision: string;
      rationale: string;
    },
    Recorded<{ path: string }>
  >(({ id, project, path, title, decision, rationale }) => [
    'vault',
    'save',
    'decision',
    '--project',
    project,
    '--review',
    id,
    '--supersedes',
    path,
    `--title=${title}`,
    `--decision=${decision}`,
    `--rationale=${rationale}`,
  ]),
  /** Each note as `<path>@<hash>`, from `vault.tidy`. */
  'vault.archive': commandWith<{ notes: string[] }, Recorded<VaultMoved>>(({ notes }) => [
    'vault',
    'archive',
    '--',
    ...notes,
  ]),
  'vault.restore': commandWith<{ notes: string[] }, Recorded<VaultMoved>>(({ notes }) => [
    'vault',
    'restore',
    '--',
    ...notes,
  ]),
  'vault.bases': command<BasesWritten>('vault', 'bases'),
  'vault.open': command<Recorded<Opened>>('vault', 'open'),
  'vault.openNote': commandWith<{ note: string }, Opened>(({ note }) => [
    'vault',
    'open',
    '--',
    note,
  ]),
  'vault.capture': commandWith<
    { session: string },
    { ok: boolean; notes: string[]; reason?: string }
  >(({ session }) => ['vault', 'capture', session]),
  'vault.source': commandWith<
    { path: string },
    { session: string; version: string; excerpt: string; matched: string[]; through: string | null }
  >(({ path }) => ['vault', 'read', '--source', '--', path]),
  'vault.read': commandWith<{ path: string }, VaultRead>(({ path }) => [
    'vault',
    'read',
    '--',
    path,
  ]),
  'vault.search': commandWith<
    { text: string; project?: string; type?: string; all?: boolean },
    VaultSearch
  >(({ text, project, type, all }) => [
    'vault',
    'search',
    ...(project ? ['--project', project] : []),
    ...(type ? ['--type', type] : []),
    ...(all ? ['--all'] : []),
    '--',
    text,
  ]),
  'vault.status': command<VaultStatus>('vault', 'status'),
  /** Obsidian's vaults and a suggested new folder, for a first vault; needs no profile. */
  'obsidian.vaults': command<VaultChoices>('obsidian', 'vaults'),
  /** Obsidian's vault manager, where "Open folder as vault" adds a vault it does not know. */
  'obsidian.manager': command<Opened>('obsidian', 'manager'),
  'vault.init': command<Recorded<{ path: string; created: string[] }>>('vault', 'init'),
};
