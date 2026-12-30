/**
 * A share's link (ADR-0041), the page's or the app's: the share's id, then its key after the `#`.
 * Links come from anywhere, so one with any other part (a host, a port, a query) is no link. The two
 * addresses of Mesa's site are link.rs's `SITES`.
 */
const LINK =
  /^(https:\/\/(?:mesaai\.dev|mesa-hq\.pages\.dev)\/s\/|mesa:\/\/share\/)[\w-]{22}#[\w-]{43}$/;
/** One into someone's own bucket: the key, then the bucket's signed address in base64url. */
const OWN =
  /^(https:\/\/(?:mesaai\.dev|mesa-hq\.pages\.dev)\/b|mesa:\/\/bucket)#[\w-]{43}\.[\w-]{1,2731}$/;

/**
 * Whether `text` has the form of a whole share link. The CLI checks it again before it reads one, and
 * says the host of a bucket's before it asks anything there.
 */
export const isShareLink = (text: string): boolean => LINK.test(text) || OWN.test(text);

/** Whether `url` is a share link macOS opens Mesa with. */
export const isAppShareLink = (url: string): boolean => url.startsWith('mesa:') && isShareLink(url);

/** One validated, redacted HTTP template. No local request or workspace metadata. */
export type SharedRequestTemplate = {
  item: [
    {
      request: { method: string; url: string; header?: { key: string }[]; body?: { raw: string } };
    },
  ];
};

/** What `mesa share read --summary` prints: a session summary or one validated request template. */
export type SharedSummary =
  | SharedSessionSummary
  | { version: 3; kind: 'apiRequest'; template: SharedRequestTemplate };

export type SharedSessionSummary = {
  crewCount?: number;
  title: string | null;
  project: string | null;
  agent: string | null;
  model: string | null;
  turns: number;
  /** Older turns are left out of the share. */
  older: boolean;
  /** Its patch's files, then those the sharer's Mesa left out of it (binary, too large, env). */
  files: { path: string | null; added: number; removed: number; leftOut: boolean }[];
  /** It has a diff to apply. */
  patch: boolean;
  /** Its repository as `host/owner/name`; none when its project has no remote. */
  repository: string | null;
  /** The projects on this Mac that are the shared one, General for a session in no project. */
  matches: string[];
  /** The files of its patch that are different in the first of them, so it does not fit there. */
  misfits: string[];
  /** Why its patch may not go in there at all. */
  unfit: string | null;
};

/** One message of a share: what was said, or a run of steps with the files they edited. */
export type SharedMessage = {
  from: 'you' | 'agent' | 'command' | 'steps';
  at: string | null;
  text: string;
  output?: string;
  steps?: { line: string; status: string }[];
  edits?: { path: string; added: number; removed: number }[];
};

/** What `mesa share show` prints: the shared conversation a session here goes on from. */
export type SharedConversation = SharedTalk & {
  /** Parent zero is the selected session. Other parents are numbered from one. */
  crew?: (SharedTalk & {
    parent: number;
    report: { kind: string; message: string } | null;
    changes: string | null;
  })[];
  startedAt: string | null;
  added: number;
  removed: number;
  /** Its changes went into the session's worktree as it started. */
  applied: boolean;
};

type SharedTalk = Pick<
  SharedSessionSummary,
  'title' | 'project' | 'agent' | 'model' | 'turns' | 'older' | 'files' | 'patch'
> & {
  messages: SharedMessage[];
};
