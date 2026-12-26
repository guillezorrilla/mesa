import type {
  Checkout,
  ConflictHandoff,
  GitBlame,
  GitBranch,
  GitBranchAction,
  GitCommit,
  GitCommitAction,
  GitComparison,
  GitDiff,
  GitDiscard,
  GitFix,
  GitGraph,
  GitLog,
  GitMessage,
  GitPathAction,
  GitPullRequestText,
  GitStatus,
  GitSync,
  GitTracking,
  HunkPick,
  RepositoryInsight,
  StashAction,
  StashCreated,
  StashEntry,
} from '@mesa/core';
import { type At, at, commandWith, type Recorded } from '../spec';

/** One hunk instead of the whole path; `--expect=` keeps a range that starts with `-` a value. */
const hunkArgs = (hunk?: HunkPick) =>
  hunk ? ['--hunk', String(hunk.index), ...(hunk.expect ? [`--expect=${hunk.expect}`] : [])] : [];

/** How a patch is read: with every unchanged line, or without the changes that are only white space. */
export type PatchLook = { full?: boolean; ignoreSpace?: boolean };
export const lookArgs = ({ full, ignoreSpace }: PatchLook) => [
  ...(full ? ['--full'] : []),
  ...(ignoreSpace ? ['--ignore-whitespace'] : []),
];
/** A command that takes a checkout and nothing else. */
const onCheckout = <Data>(verb: string) =>
  commandWith<At, Data>(({ project, checkout }) => ['git', verb, ...at(checkout), '--', project]);
/** Always `--yes`: the app asks in its own dialog first. */
const onRemote = (verb: 'push' | 'pull') =>
  commandWith<At, Recorded<GitSync>>(({ project, checkout }) => [
    'git',
    verb,
    ...at(checkout),
    '--yes',
    '--',
    project,
  ]);
/** A path, or one hunk of it, in or out of the index. */
const onPath = (verb: 'stage' | 'unstage') =>
  commandWith<At & { path: string; hunk?: HunkPick }, Recorded<GitPathAction>>(
    ({ project, checkout, path, hunk }) => [
      'git',
      verb,
      ...at(checkout),
      ...hunkArgs(hunk),
      '--',
      project,
      path,
    ],
  );
const onBranch = (verb: 'checkout' | 'delete') =>
  commandWith<At & { name: string }, Recorded<GitBranchAction>>(({ project, checkout, name }) => [
    'git',
    'branch',
    verb,
    ...at(checkout),
    '--',
    project,
    name,
  ]);
const onStash = (verb: 'apply' | 'pop' | 'drop') =>
  commandWith<At & { ref: string; oid: string }, Recorded<StashAction>>(
    ({ project, checkout, ref, oid }) => [
      'git',
      'stash',
      verb,
      ...at(checkout),
      `--oid=${oid}`,
      '--',
      project,
      ref,
    ],
  );
/** One of the three actions on a commit. */
const onCommit = (action: GitCommitAction['action']) =>
  commandWith<At & { commit: string }, Recorded<GitCommitAction>>(
    ({ project, checkout, commit }) => ['git', action, ...at(checkout), '--', project, commit],
  );

/** Git commands over a project's checkout. */
export const gitCommands = {
  'git.insight': onCheckout<RepositoryInsight>('insight'),
  'git.status': onCheckout<GitStatus>('status'),
  'git.diff': commandWith<
    At & PatchLook & { paths?: string[]; staged?: boolean; untracked?: boolean; base?: string },
    GitDiff
  >(({ project, checkout, paths = [], staged, untracked, base, ...look }) => [
    'git',
    'diff',
    ...at(checkout),
    ...(staged ? ['--staged'] : []),
    ...(untracked ? ['--untracked'] : []),
    ...(base ? ['--base', base] : []),
    ...lookArgs(look),
    '--',
    project,
    ...paths,
  ]),
  'git.stage': onPath('stage'),
  'git.unstage': onPath('unstage'),
  /** Always `--yes`: the Git tab asks in its own dialog first. */
  'git.discard': commandWith<At & { paths: string[]; all?: boolean }, Recorded<GitDiscard>>(
    ({ project, checkout, paths, all }) => [
      'git',
      'discard',
      ...at(checkout),
      ...(all ? ['--all'] : []),
      '--yes',
      '--',
      project,
      ...(all ? [] : paths),
    ],
  ),
  'git.commit': commandWith<At & { message: string }, Recorded<GitCommit>>(
    ({ project, checkout, message }) => [
      'git',
      'commit',
      ...at(checkout),
      `--message=${message}`,
      '--',
      project,
    ],
  ),
  'git.message': onCheckout<GitMessage>('message'),
  'git.fix': onCheckout<GitFix>('fix'),
  'git.resolve': onCheckout<ConflictHandoff>('resolve'),
  'git.prText': commandWith<At & { base?: string }, GitPullRequestText>(
    ({ project, checkout, base }) => [
      'git',
      'pr-text',
      ...(base ? ['--base', base] : []),
      ...at(checkout),
      '--',
      project,
    ],
  ),
  'git.branches': onCheckout<{
    checkout: Checkout;
    branches: GitBranch[];
    remotes: string[];
    default?: string | null;
    /** The commits it has that the default branch lacks. */
    ahead?: number | null;
  }>('branches'),
  'git.branchCreate': commandWith<At & { name: string; base?: string }, Recorded<GitBranchAction>>(
    ({ project, checkout, name, base }) => [
      'git',
      'branch',
      'create',
      ...at(checkout),
      ...(base ? ['--base', base] : []),
      '--',
      project,
      name,
    ],
  ),
  'git.branchCheckout': onBranch('checkout'),
  'git.branchDelete': onBranch('delete'),
  'git.stashes': onCheckout<{ checkout: Checkout; stashes: StashEntry[] }>('stashes'),
  'git.stashCreate': commandWith<At & { message?: string }, Recorded<StashCreated>>(
    ({ project, checkout, message }) => [
      'git',
      'stash',
      'create',
      ...at(checkout),
      ...(message ? [`--message=${message}`] : []),
      '--',
      project,
    ],
  ),
  'git.stashApply': onStash('apply'),
  'git.stashPop': onStash('pop'),
  'git.stashDrop': onStash('drop'),
  'git.tracking': onCheckout<GitTracking>('tracking'),
  'git.push': onRemote('push'),
  'git.pull': onRemote('pull'),
  'git.checkout': onCommit('checkout'),
  'git.cherryPick': onCommit('cherry-pick'),
  'git.revert': onCommit('revert'),
  'git.blame': commandWith<At & { path: string }, GitBlame>(({ project, checkout, path }) => [
    'git',
    'blame',
    ...at(checkout),
    '--',
    project,
    path,
  ]),
  /** `=` keeps what a person typed a value, whatever it starts with. */
  'git.log': commandWith<At & { path?: string; search?: string; skip?: number }, GitLog>(
    ({ project, checkout, path, search, skip }) => [
      'git',
      'log',
      ...at(checkout),
      ...(path ? [`--path=${path}`] : []),
      ...(search ? [`--search=${search}`] : []),
      ...(skip ? ['--skip', String(skip)] : []),
      '--',
      project,
    ],
  ),
  'git.graph': commandWith<At & { branch?: string; skip?: number }, GitGraph>(
    ({ project, checkout, branch, skip }) => [
      'git',
      'graph',
      ...at(checkout),
      ...(branch ? ['--branch', branch] : []),
      ...(skip ? ['--skip', String(skip)] : []),
      '--',
      project,
    ],
  ),
  'git.compare': commandWith<
    At & PatchLook & { base: string; head: string; paths?: string[] },
    GitComparison
  >(({ project, checkout, base, head, paths = [], ...look }) => [
    'git',
    'compare',
    ...at(checkout),
    ...lookArgs(look),
    '--',
    project,
    base,
    head,
    ...paths,
  ]),
};
