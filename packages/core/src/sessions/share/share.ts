/** What `mesa share` prints of the shares this Mac makes (CONTEXT.md, Share). */

/** What a share holds; a share made before Mesa counted something has none of it. */
type Holds = {
  bytes: number;
  turns: number | null;
  /** Every turn the session had, with those the person left out. */
  allTurns: number | null;
  files: number | null;
  added: number | null;
  removed: number | null;
};

/** What would leave this Mac, asked before a person says yes (the refusal's `details`). */
export type SharePreview = Holds & {
  reason: 'not_agreed';
  title: string;
  /** Its repository's address, which goes with it; none when its project has no remote. */
  repository: string | null;
  turns: number;
  allTurns: number;
  files: number;
  added: number;
  removed: number;
  steps: number;
  /** How many secrets were replaced. */
  replaced: number;
  /** Why the diff is not in it, when it was wanted. */
  withoutDiff?: string;
  /** It goes to the person's own bucket. */
  own: boolean;
  days: number;
};

/** One of `mesa share list`, without its key. */
export type ShareRow = Holds & {
  id: string;
  session: string;
  at: string;
  expiresAt: string;
  store: string;
  own: boolean;
  /** Its link opens nothing any more; in the person's bucket the file is still there. */
  ended: boolean;
  diff: boolean | null;
  title: string | null;
  project: string | null;
};

export type ShareBucket = {
  kind: 's3' | 'gcs';
  endpoint: string;
  bucket: string;
  region: string;
  prefix: string;
};

/** `mesa share store show`: where new shares go, and the person's bucket. */
export type ShareStore = {
  store: 'mesa' | 'own';
  bucket: ShareBucket | null;
  /** The bucket's access key is in the Keychain. */
  key: boolean;
  maxDays: number;
  corsRule: string | null;
};

/** `mesa share store test`: each check of the bucket, in order, until one stops the rest. */
export type ShareStoreTest = {
  passed: boolean;
  bucket: string;
  checks: {
    check: 'upload' | 'read' | 'cors' | 'private' | 'delete';
    ok: boolean;
    message?: string;
    reason?: string | null;
  }[];
  corsRule: string;
};
