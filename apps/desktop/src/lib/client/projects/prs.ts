import type {
  Agent,
  CheckLog,
  KeptPrList,
  MergeMethod,
  PrAnswer,
  PrChecks,
  PrCreated,
  PrDefaults,
  PrDetail,
  PrDraft,
  PrFileText,
  PrList,
  PrMergeMethod,
  PrPatch,
  PrSetupRow,
  Recorded,
  ReviewDelivery,
  ReviewMode,
  ReviewVoice,
  SessionReview,
} from '@mesa/core';
import { at, command, commandWith, commandWithStdin } from '../spec';

/** What `mesa prs start` answers: the session it opened, or the review of that PR already running. */
type ReviewStarted = { session: string; guard: 'deny-rules' | 'prompt' } & (
  | { existing: true; mode: 'drafts' | 'post' }
  | { existing: false; round: number; mode: SessionReview['mode']; worktree: string; head: string }
);

/** What `mesa prs merge` answers: the PR, its method and the head it merged, with the receipt. */
type PrMerged = {
  project: string;
  number: number;
  /** None when auto-merge went off. */
  method: PrMergeMethod | null;
  head: string;
  checks: 'failing' | 'passing' | 'pending' | null;
  autoMerge: MergeMethod | null;
} & Pick<Recorded<unknown>, 'receipt'>;

/** One pull request: its project and number. */
export type PrRef = { project: string; number: number };
/** A project's pull request, by its branch or its number. */
export type WhichPr = { branch: string } | { number: number };

/** Lines of one side of a file; `line` is the last one of a range. */
export type LinesPlace = { path: string; line: number; from?: number; side: 'old' | 'new' };
/** A question about lines and its answer. */
export type PrAskTurn = { question: string; answer: string };
/** Where a new draft goes: on lines, or in a thread. */
export type DraftPlace = LinesPlace | { replyTo: string };

/** What a review can be finished as. */
export type FinishAs = 'comment' | 'approve' | 'changes';

/** What `mesa prs finish` answers: how many drafts went, and how many findings were held back. */
type ReviewFinished = { verdict: FinishAs; text: boolean; comments: number; heldBack: number };

type Kept = Pick<Recorded<unknown>, 'receipt' | 'warning'>;

const linesFlags = ({ path, line, from, side }: LinesPlace) => [
  `--path=${path}`,
  `--line=${line}`,
  ...(from === undefined ? [] : [`--from=${from}`]),
  `--side=${side}`,
];

/** The Reviews screen's commands (CONTEXT.md, PR review). */
export const prsCommands = {
  /**
   * The open PRs that need me and my own, every project's or `project`'s; `all` adds the ones not for me, and
   * `done` the ones I approved, have unsent drafts on, or reviewed and that closed this week. `fresh`
   * reads each listed Bitbucket one again, not only what changed.
   */
  prs: commandWith<{ project?: string; all?: boolean; done?: boolean; fresh?: boolean }, PrList>(
    ({ project, all, done, fresh }) => [
      'prs',
      ...(project ? ['--project', project] : []),
      ...(all ? ['--all'] : []),
      ...(done ? ['--done'] : []),
      ...(fresh ? ['--fresh'] : []),
    ],
  ),
  /** The list of `prs` with `done` as it was last read, at once; each project's part changes as it is read. */
  'prs.kept': commandWith<{ project?: string }, KeptPrList>(({ project }) => [
    'prs',
    '--kept',
    ...(project ? ['--project', project] : []),
  ]),
  /** Each project's (or `project`'s) PR provider and whether its CLI (gh, twg) is installed and signed in. */
  'prs.setup': commandWith<{ project?: string }, PrSetupRow[]>(({ project }) => [
    'prs',
    'setup',
    ...(project ? ['--project', project] : []),
  ]),
  /** One PR in full: where it stands for me, everyone's threads, my Pending drafts, and its files. */
  'prs.show': commandWith<PrRef, PrDetail>(({ project, number }) => [
    'prs',
    'show',
    '--',
    project,
    String(number),
  ]),
  /** The PR as `prs.show` last gave it, at once; null when none is kept. */
  'prs.showKept': commandWith<PrRef, PrDetail | null>(({ project, number }) => [
    'prs',
    'show',
    '--kept',
    '--',
    project,
    String(number),
  ]),
  /**
   * The PR's changes as diff rows, read when it opens (mesa prs diff leaves the patch out); with `since`
   * only what came after my last review.
   */
  'prs.diff': commandWith<PrRef & { since?: true }, Omit<PrPatch, 'patch'>>(
    ({ project, number, since }) => [
      'prs',
      'diff',
      ...(since ? ['--since-review'] : []),
      '--',
      project,
      String(number),
    ],
  ),
  /** One of its files whole, as it is at the PR's head; a usage error when it is too large or no text. */
  'prs.file': commandWith<PrRef & { path: string }, PrFileText>(({ project, number, path }) => [
    'prs',
    'file',
    `--path=${path}`,
    '--',
    project,
    String(number),
  ]),
  /** A pull request, a branch's or by its number, with its checks and every comment on it. */
  'prs.checks': commandWith<{ project: string } & WhichPr, PrChecks>(({ project, ...which }) => [
    'prs',
    'checks',
    ...('branch' in which
      ? [`--branch=${which.branch}`, '--', project]
      : ['--', project, String(which.number)]),
  ]),
  /** Pushes a checkout's branch and opens a pull request from it; `yes` after a guardrail's ask. */
  'prs.create': commandWith<
    {
      project: string;
      checkout?: string;
      title: string;
      body: string;
      base: string;
      draft: boolean;
      yes?: boolean;
    },
    PrCreated & Pick<Recorded<unknown>, 'receipt' | 'warning'>
  >(({ project, checkout, title, body, base, draft, yes }) => [
    'prs',
    'create',
    ...at(checkout),
    `--title=${title}`,
    `--body=${body}`,
    `--base=${base}`,
    ...(draft ? ['--draft'] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    project,
  ]),
  /** The end of one check's log, by the `log` prs.checks gives it. */
  'prs.log': commandWith<{ project: string; log: string }, CheckLog>(({ project, log }) => [
    'prs',
    'log',
    '--',
    project,
    log,
  ]),
  /** Sends a session's agent a comment, or a check's log to fix; core reads it again and fences it. */
  'prs.send': commandWith<
    { session: string; number: number; yes?: boolean } & ({ comment: string } | { log: string }),
    ReviewDelivery
  >(({ session, number, yes, ...what }) => [
    'prs',
    'send',
    '--no-from',
    'log' in what ? `--log=${what.log}` : `--comment=${what.comment}`,
    ...(yes ? ['--yes'] : []),
    '--',
    session,
    String(number),
  ]),
  /**
   * Starts a review session on the PR in a worktree at its head, or names the one running; `mode`
   * says whether it leaves drafts or posts its comments once written (core refuses a post for
   * non-Claude agents).
   */
  'prs.start': commandWith<PrRef & { mode: ReviewMode }, ReviewStarted>(
    ({ project, number, mode }) => ['prs', 'start', `--${mode}`, '--', project, String(number)],
  ),
  /** What the project's reviews usually do with their comments; `review` changes it. */
  'prs.defaults': commandWith<{ project: string; review?: ReviewMode }, PrDefaults>(
    ({ project, review }) => [
      'prs',
      'defaults',
      ...(review ? ['--review', review] : []),
      '--',
      project,
    ],
  ),
  /** Leaves a Pending draft on the PR; a place its provider takes no comment on is refused. */
  'prs.draft': commandWith<PrRef & { text: string; place: DraftPlace }, PrDraft & Kept>(
    ({ project, number, text, place }) => [
      'prs',
      'draft',
      `--text=${text}`,
      ...('replyTo' in place ? [`--reply-to=${place.replyTo}`] : linesFlags(place)),
      '--',
      project,
      String(number),
    ],
  ),
  /**
   * Asks the project's agent about lines of the PR or, with no question, for my review's summary from my
   * drafts. It can only answer, and nothing is kept or sent. `id` names it for prs.cancelAsk; `agent`
   * answers instead of the project's; `earlier` are the turns it follows up.
   */
  'prs.ask': commandWithStdin<
    PrRef & {
      id: string;
      about?: { place: LinesPlace; text: string };
      agent?: Agent;
      earlier?: PrAskTurn[];
    },
    PrAnswer
  >(
    ({ project, number, id, about, agent, earlier }) => [
      'prs',
      'ask',
      ...(about ? [`--text=${about.text}`, ...linesFlags(about.place)] : ['--summary']),
      ...(agent ? [`--agent=${agent}`] : []),
      ...(earlier ? ['--follow-up'] : []),
      `--id=${id}`,
      '--',
      project,
      String(number),
    ],
    ({ earlier }) =>
      earlier && JSON.stringify(earlier.map(({ question, answer }) => ({ question, answer }))),
  ),
  /** Ends a question that runs, and its agent with it; not `cancelled` when none does. */
  'prs.cancelAsk': commandWith<PrRef & { id: string }, { cancelled: boolean }>(
    ({ project, number, id }) => ['prs', 'ask', `--cancel=${id}`, '--', project, String(number)],
  ),
  /** Makes an agent's finding my own draft; one held back gets a new id. */
  'prs.keep': commandWith<PrRef & { id: string }, { id: string } & Kept>(
    ({ project, number, id }) => ['prs', 'keep', '--', project, String(number), id],
  ),
  /** Changes the words of one of my Pending drafts, or of a finding, which makes it mine. */
  'prs.editDraft': commandWith<PrRef & { id: string; text: string }, { id: string } & Kept>(
    ({ project, number, id, text }) => [
      'prs',
      'edit-draft',
      `--text=${text}`,
      '--',
      project,
      String(number),
      id,
    ],
  ),
  /**
   * Sends my review of the PR with a verdict: my Pending drafts, and `text` as its words. Nothing goes
   * when the branch moved from `head`, the one that was read.
   */
  'prs.finish': commandWith<
    PrRef & { as: FinishAs; text: string; head?: string },
    ReviewFinished & Kept
  >(({ project, number, as, text, head }) => [
    'prs',
    'finish',
    `--as=${as}`,
    ...(text.trim() ? [`--text=${text}`] : []),
    ...(head ? [`--head=${head}`] : []),
    '--',
    project,
    String(number),
  ]),
  /** Deletes one of my Pending drafts on the PR, or a finding. */
  'prs.discard': commandWith<PrRef & { id: string }, { id: string }>(({ project, number, id }) => [
    'prs',
    'discard',
    '--',
    project,
    String(number),
    id,
  ]),
  /** Resolves a thread on the PR, or opens it again. */
  'prs.resolve': commandWith<
    PrRef & { thread: string; reopen?: boolean },
    { thread: string; resolved: boolean }
  >(({ project, number, thread, reopen }) => [
    'prs',
    'resolve',
    ...(reopen ? ['--reopen'] : []),
    '--',
    project,
    String(number),
    thread,
  ]),
  /**
   * Merges the PR with `method` (its repository's default when not said), never past its rules, and
   * only at `head`, the one that was read; `yes` is the person's confirm to try when a check fails, it
   * conflicts or a rule holds it back, which core refuses otherwise. `auto` turns GitHub auto-merge on
   * (with `method`) or off instead of merging now.
   */
  'prs.merge': commandWith<
    PrRef & { method?: PrMergeMethod; yes?: boolean; head?: string; auto?: 'on' | 'off' },
    PrMerged
  >(({ project, number, method, yes, head, auto }) => [
    'prs',
    'merge',
    '--caller',
    'app',
    ...(auto === 'on' ? ['--auto'] : auto === 'off' ? ['--disable-auto'] : []),
    ...(method ? [`--${method}`] : []),
    ...(yes ? ['--yes'] : []),
    ...(head ? [`--head=${head}`] : []),
    '--',
    project,
    String(number),
  ]),
  /** The profile's Review voice: the file review sessions write comments in, and its text when set. */
  'prs.voice': command<ReviewVoice>('prs', 'voice'),
};
