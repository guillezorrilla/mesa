/** What `mesa share` prints of the shares this Mac makes (CONTEXT.md, Share). */

/** What a share holds; a share made before Mesa counted something has none of it. */
type Holds = {
  bytes: number;
  crewCount?: number | null;
  turns: number | null;
  /** Every turn the session had, with those the person left out. */
  allTurns: number | null;
  files: number | null;
  added: number | null;
  removed: number | null;
};

/** Who can open a share: anyone with its link, or the people of the company alone. */
export type ShareAudience = 'link' | 'company';

/** What would leave this Mac, asked before a person says yes (the refusal's `details`). */
export type SharePreview = Holds & {
  reason: 'not_agreed';
  /** Confirm these crew IDs when sending this preview. */
  expect?: string;
  crew?: {
    title: string;
    project: string;
    repository: string | null;
    turns: number;
    parent: number;
    hasReport: boolean;
  }[];
  /** The largest conversation, for the per-session limit. */
  maxTurns?: number;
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
  /** It goes to a server other than Mesa's, such as the company's. */
  ownServer: boolean;
  audience: ShareAudience;
  days: number;
};

/** One of `mesa share list`, without its key. */
export type ShareRow = Holds & {
  kind?: 'apiRequest';
  id: string;
  session: string;
  at: string;
  expiresAt: string;
  store: string;
  own: boolean;
  /** `store` is a server other than Mesa's, such as the company's. */
  ownServer: boolean;
  audience: ShareAudience;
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
  /** What is known of the bucket: its provider has steps in Mesa, or is none of those. */
  setup: ShareBucketSetup | null;
  maxDays: number;
  corsRule: string | null;
};

/** The providers `mesa share store guide` has steps for. */
export type ShareProvider = 'aws' | 'gcs' | 'r2' | 'b2';

export type ShareBucketSetup = {
  provider: ShareProvider | null;
  label: string | null;
  place: string | null;
  placeName: string | null;
  /** When old files are deleted; none when Mesa set no rule. */
  days: number | null;
  /** What the key is called at the provider. */
  key: string | null;
};

/** A page of the provider's and what to press there; words between ** are names on it. */
export type ShareGuideStep = {
  id: 'bucket' | 'clean' | 'allow' | 'key';
  title: string;
  opens: string;
  url: string;
  lines: string[];
  copy: { label: string; value: string }[];
};

/** `mesa share store guide`: what is made at a provider, how, and how to undo it. */
export type ShareGuide = {
  provider: ShareProvider;
  label: string;
  make: 'new' | 'have' | 'rule' | 'key';
  options: {
    bucket: string;
    place: string;
    folder: string;
    days: number | null;
    key: string;
  };
  /** The nearest first; none where the provider decides. */
  places: { id: string; name: string }[];
  unique: string;
  makes: string[];
  needs: string | null;
  /** The one command to paste in `terminal`; without them, `steps`. */
  command: string | null;
  terminal: { name: string; url: string } | null;
  steps: ShareGuideStep[];
  undo: string;
  alert: { label: string; url: string };
};

/** `mesa share store name`. */
export type ShareBucketName = {
  name: string;
  state: 'free' | 'taken' | 'wrong' | 'unknown';
  message: string;
  suggestion: string | null;
};

/** `mesa share store connect`: the bucket saved and used, and what its try found. */
export type ShareConnected = ShareStore & {
  tested: ShareStoreTest & {
    /** The delete rule to add by hand, when the bucket's own were left alone. */
    deleteRule: string | null;
  };
};

/** `mesa share store test`: each check of the bucket, in order, until one stops the rest. */
export type ShareStoreTest = {
  passed: boolean;
  bucket: string;
  checks: {
    check: 'upload' | 'read' | 'cors' | 'private' | 'delete' | 'rights';
    ok: boolean;
    message?: string;
    reason?: string | null;
  }[];
  corsRule: string;
};
