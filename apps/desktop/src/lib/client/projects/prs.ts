import type {
  CheckLog,
  MergeMethod,
  PrChecks,
  PrCreated,
  PrDefaults,
  PrDetail,
  PrFileText,
  PrList,
  PrPatch,
  PrSetupRow,
  Recorded,
  ReviewDelivery,
  ReviewMode,
  ReviewVoice,
  SessionReview,
} from '@mesa/core';
import { at, command, commandWith } from '../spec';

/** What `mesa prs start` answers: the session it opened, or the review of that PR already running. */
type ReviewStarted = { session: string; guard: 'deny-rules' | 'prompt' } & (
  | { existing: true; mode: 'drafts' | 'post' }
  | { existing: false; round: number; mode: SessionReview['mode']; worktree: string; head: string }
);

/** What `mesa prs merge` answers: the PR, its method and the head it merged, with the receipt. */
type PrMerged = {
  project: string;
  number: number;
  method: MergeMethod;
  head: string;
  checks: 'failing' | 'passing' | 'pending' | null;
  autoMerge: MergeMethod | null;
} & Pick<Recorded<unknown>, 'receipt'>;

/** One pull request: its project and number. */
export type PrRef = { project: string; number: number };

/** The Reviews screen's commands (CONTEXT.md, PR review). */
export const prsCommands = {
  /**
   * The open PRs that need me, every project's or `project`'s; `all` adds the ones not for me, and
   * `done` the ones I approved, have unsent drafts on, or reviewed and that closed this week.
   */
  prs: commandWith<{ project?: string; all?: boolean; done?: boolean }, PrList>(
    ({ project, all, done }) => [
      'prs',
      ...(project ? ['--project', project] : []),
      ...(all ? ['--all'] : []),
      ...(done ? ['--done'] : []),
    ],
  ),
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
  /** A branch's pull request, its checks and every comment on it (the Checks panel). */
  'prs.checks': commandWith<{ project: string; branch: string }, PrChecks>(
    ({ project, branch }) => ['prs', 'checks', `--branch=${branch}`, '--', project],
  ),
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
  /** Deletes one of my Pending drafts on the PR. */
  'prs.discard': commandWith<PrRef & { id: string }, { id: string }>(({ project, number, id }) => [
    'prs',
    'discard',
    '--',
    project,
    String(number),
    id,
  ]),
  /** Resolves one of my threads on a GitHub PR, or opens it again. */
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
   * Merges the PR through gh with `method` (squash by default), never with --admin; `yes` is the
   * person's confirm to merge when a check fails or it conflicts, which core refuses otherwise.
   * `auto` turns GitHub auto-merge on (with `method`) or off instead of merging now.
   */
  'prs.merge': commandWith<
    PrRef & { method?: MergeMethod; yes?: boolean; auto?: 'on' | 'off' },
    PrMerged
  >(({ project, number, method, yes, auto }) => [
    'prs',
    'merge',
    '--caller',
    'app',
    ...(auto === 'on' ? ['--auto'] : auto === 'off' ? ['--disable-auto'] : []),
    ...(method ? [`--${method}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    project,
    String(number),
  ]),
  /** The profile's Review voice: the file review sessions write comments in, and its text when set. */
  'prs.voice': command<ReviewVoice>('prs', 'voice'),
};
