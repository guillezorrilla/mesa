/** A note to consider archiving (`mesa vault tidy`). */
export type VaultTidyItem = {
  path: string;
  project?: string;
  /** A newer decision replaced it, or a newer note says much the same. */
  reason: 'superseded' | 'duplicate';
  /** The note that stays. */
  keep: string;
  /** What it said when listed: `mesa vault archive` takes `<path>@<hash>`. */
  hash: string;
};

export type VaultTidy = { vault: string; total: number; items: VaultTidyItem[] };

/** What `mesa vault archive` or `mesa vault restore` moved. */
export type VaultMoved = { changed: boolean; notes: { from: string; to: string }[] };
