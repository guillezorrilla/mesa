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

export type VaultTidy = {
  vault: string;
  total: number;
  items: VaultTidyItem[];
  reviews?: SourceReview[];
};

/** What `mesa vault archive` or `mesa vault restore` moved. */
export type VaultMoved = { changed: boolean; notes: { from: string; to: string }[] };

export type SourcePassage =
  | { unavailable: true; snapshot: string; paragraph: number | null }
  | {
      unavailable?: false;
      snapshot: string;
      title: string | null;
      source: string;
      item: string;
      url: string;
      revision: string | null;
      fetched: string;
      paragraph: number | null;
      passage: string | null;
    };

export type SourceReview = {
  id: string;
  preview?: string;
  project: string;
  path: string;
  title: string;
  otherTitle?: string;
  statement: string;
  reason: 'changed' | 'missing' | 'unknown' | 'contradiction';
  before: SourcePassage | null;
  after: SourcePassage | null;
  other?: string;
  otherStatement?: string;
};
