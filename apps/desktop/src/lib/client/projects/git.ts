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
import { commandWith, type Recorded } from '../spec';

/** One hunk instead of the whole path; `--expect=` keeps a range that starts with `-` a value. */
const hunkArgs = (hunk?: HunkPick) =>
  hunk ? ['--hunk', String(hunk.index), ...(hunk.expect ? [`--expect=${hunk.expect}`] : [])] : [];

type At = { project: string; checkout?: string };
const at = (checkout?: string) => (checkout ? ['--checkout', checkout] : []);
/** How a patch is read: with every unchanged line, or without the changes that are only white space. */
export type PatchLook = { full?: boolean; ignoreSpace?: boolean };
export const lookArgs = ({ full, ignoreSpace }: PatchLook) => [
  ...(full ? ['--full'] : []),
  ...(ignoreSpace ? ['--ignore-whitespace'] : []),
];
/** One of the three actions on a commit. */
const onCommit = (action: GitCommitAction['action']) =>
  commandWith<At & { commit: string }, Recorded<GitCommitAction>>(
    ({ project, checkout, commit }) => ['git', action, ...at(checkout), '--', project, commit],
  );

/** Git commands over a project's checkout. */
export const gitCommands = {
  'git.insight': commandWith<{ project: string; checkout?: string }, RepositoryInsight>(
    ({ project, checkout }) => [
      'git',
      'insight',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'git.status': commandWith<{ project: string; checkout?: string }, GitStatus>(
    ({ project, checkout }) => [
      'git',
      'status',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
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
  'git.stage': commandWith<
    { project: string; checkout?: string; path: string; hunk?: HunkPick },
    Recorded<GitPathAction>
  >(({ project, checkout, path, hunk }) => [
    'git',
    'stage',
    ...(checkout ? ['--checkout', checkout] : []),
    ...hunkArgs(hunk),
    '--',
    project,
    path,
  ]),
  'git.unstage': commandWith<
    { project: string; checkout?: string; path: string; hunk?: HunkPick },
    Recorded<GitPathAction>
  >(({ project, checkout, path, hunk }) => [
    'git',
    'unstage',
    ...(checkout ? ['--checkout', checkout] : []),
    ...hunkArgs(hunk),
    '--',
    project,
    path,
  ]),
  /** Always `--yes`: the Git tab asks in its own dialog first. */
  'git.discard': commandWith<
    { project: string; checkout?: string; paths: string[]; all?: boolean },
    Recorded<GitDiscard>
  >(({ project, checkout, paths, all }) => [
    'git',
    'discard',
    ...(checkout ? ['--checkout', checkout] : []),
    ...(all ? ['--all'] : []),
    '--yes',
    '--',
    project,
    ...(all ? [] : paths),
  ]),
  'git.commit': commandWith<
    { project: string; checkout?: string; message: string },
    Recorded<GitCommit>
  >(({ project, checkout, message }) => [
    'git',
    'commit',
    ...(checkout ? ['--checkout', checkout] : []),
    `--message=${message}`,
    '--',
    project,
  ]),
  'git.message': commandWith<{ project: string; checkout?: string }, GitMessage>(
    ({ project, checkout }) => [
      'git',
      'message',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'git.fix': commandWith<{ project: string; checkout?: string }, GitFix>(
    ({ project, checkout }) => [
      'git',
      'fix',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'git.resolve': commandWith<{ project: string; checkout?: string }, ConflictHandoff>(
    ({ project, checkout }) => [
      'git',
      'resolve',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'git.prText': commandWith<
    { project: string; checkout?: string; base?: string },
    GitPullRequestText
  >(({ project, checkout, base }) => [
    'git',
    'pr-text',
    ...(base ? ['--base', base] : []),
    ...(checkout ? ['--checkout', checkout] : []),
    '--',
    project,
  ]),
  'git.branches': commandWith<
    { project: string; checkout?: string },
    {
      checkout: Checkout;
      branches: GitBranch[];
      remotes: string[];
      default?: string | null;
      /** The commits it has that the default branch lacks. */
      ahead?: number | null;
    }
  >(({ project, checkout }) => [
    'git',
    'branches',
    ...(checkout ? ['--checkout', checkout] : []),
    '--',
    project,
  ]),
  'git.branchCreate': commandWith<
    { project: string; checkout?: string; name: string; base?: string },
    Recorded<GitBranchAction>
  >(({ project, checkout, name, base }) => [
    'git',
    'branch',
    'create',
    ...(checkout ? ['--checkout', checkout] : []),
    ...(base ? ['--base', base] : []),
    '--',
    project,
    name,
  ]),
  'git.branchCheckout': commandWith<
    { project: string; checkout?: string; name: string },
    Recorded<GitBranchAction>
  >(({ project, checkout, name }) => [
    'git',
    'branch',
    'checkout',
    ...(checkout ? ['--checkout', checkout] : []),
    '--',
    project,
    name,
  ]),
  'git.branchDelete': commandWith<
    { project: string; checkout?: string; name: string },
    Recorded<GitBranchAction>
  >(({ project, checkout, name }) => [
    'git',
    'branch',
    'delete',
    ...(checkout ? ['--checkout', checkout] : []),
    '--',
    project,
    name,
  ]),
  'git.stashes': commandWith<
    { project: string; checkout?: string },
    { checkout: Checkout; stashes: StashEntry[] }
  >(({ project, checkout }) => [
    'git',
    'stashes',
    ...(checkout ? ['--checkout', checkout] : []),
    '--',
    project,
  ]),
  'git.stashCreate': commandWith<
    { project: string; checkout?: string; message?: string },
    Recorded<StashCreated>
  >(({ project, checkout, message }) => [
    'git',
    'stash',
    'create',
    ...(checkout ? ['--checkout', checkout] : []),
    ...(message ? [`--message=${message}`] : []),
    '--',
    project,
  ]),
  'git.stashApply': commandWith<
    { project: string; checkout?: string; ref: string; oid: string },
    Recorded<StashAction>
  >(({ project, checkout, ref, oid }) => [
    'git',
    'stash',
    'apply',
    ...(checkout ? ['--checkout', checkout] : []),
    `--oid=${oid}`,
    '--',
    project,
    ref,
  ]),
  'git.stashPop': commandWith<
    { project: string; checkout?: string; ref: string; oid: string },
    Recorded<StashAction>
  >(({ project, checkout, ref, oid }) => [
    'git',
    'stash',
    'pop',
    ...(checkout ? ['--checkout', checkout] : []),
    `--oid=${oid}`,
    '--',
    project,
    ref,
  ]),
  'git.stashDrop': commandWith<
    { project: string; checkout?: string; ref: string; oid: string },
    Recorded<StashAction>
  >(({ project, checkout, ref, oid }) => [
    'git',
    'stash',
    'drop',
    ...(checkout ? ['--checkout', checkout] : []),
    `--oid=${oid}`,
    '--',
    project,
    ref,
  ]),
  'git.tracking': commandWith<{ project: string; checkout?: string }, GitTracking>(
    ({ project, checkout }) => [
      'git',
      'tracking',
      ...(checkout ? ['--checkout', checkout] : []),
      '--',
      project,
    ],
  ),
  'git.push': commandWith<{ project: string; checkout?: string }, Recorded<GitSync>>(
    ({ project, checkout }) => [
      'git',
      'push',
      ...(checkout ? ['--checkout', checkout] : []),
      '--yes',
      '--',
      project,
    ],
  ),
  'git.pull': commandWith<{ project: string; checkout?: string }, Recorded<GitSync>>(
    ({ project, checkout }) => [
      'git',
      'pull',
      ...(checkout ? ['--checkout', checkout] : []),
      '--yes',
      '--',
      project,
    ],
  ),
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
