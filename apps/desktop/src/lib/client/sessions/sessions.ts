import type {
  AdvertisedUrl,
  Agent,
  Answered,
  ChatAttachment,
  ChatQueued,
  ConversationSearch,
  CrewRow,
  DecisionDeliveryStatus,
  DescendantResult,
  DiscoveryAdoption,
  EachResult,
  GitBranchDiff,
  GridGroup,
  InstructionStatus,
  ManagedRow,
  MergePreview,
  NativeDiscovery,
  NativeHistory,
  PendingPrompt,
  Removed,
  Sent,
  SessionChat,
  SessionControls,
  SessionImage,
  SessionMerge,
  SessionModel,
  SessionRecord,
  SharedSummary,
  StopOutcome,
  TreeRow,
  View,
} from '@mesa/core';
import type { QuestionAnswer } from '@mesa/core/browser';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { lookArgs, type PatchLook } from '../projects/git';
import { command, commandWith, commandWithStdin, type Recorded } from '../spec';

/** What `mesa read` and `mesa unread` print: one session's mark, or each one's. */
type Mark = { id: string; unread: boolean };
type Marks = Mark | Mark[];

/** The Board's commands: its sessions, their Grid groups, and images sent to one. */
export const sessionsCommands = {
  'grid.list': command<GridGroup[]>('grid'),
  'grid.save': commandWith<GridGroup, Recorded<{ groups: GridGroup[] }>>(
    ({ name, project, sessions }) => [
      'grid',
      'save',
      ...(project ? ['--project', project] : []),
      '--',
      name,
      ...sessions,
    ],
  ),
  'grid.remove': commandWith<{ name: string }, Recorded<{ groups: GridGroup[] }>>(({ name }) => [
    'grid',
    'remove',
    '--',
    name,
  ]),
  // The board as mesa orders it: attention, children under their parent.
  // --full: every field, as the app reads them, even from inside a session's window (agent-view.ts).
  // --bots: the bots' sessions too, which the Bots group shows.
  // Given up soon, so one look that never answers does not freeze the sidebar (#1431).
  'sessions.list': {
    ...command<TreeRow[]>('sessions', '--tree', '--bots', '--full'),
    limitMs: 30_000,
  },
  /** The local URLs sessions' dev servers printed, listening first (Advertised URL). */
  'sessions.ports': command<{ ports: AdvertisedUrl[] }>('ports'),
  // The archived sessions, newest archive first: Mesa's own, so no foreign row.
  'sessions.archived': command<ManagedRow[]>('sessions', '--archived', '--full'),
  'image.preview': commandWith<{ id: string; path: string }, SessionImage>(({ id, path }) => [
    'image',
    'preview',
    '--',
    id,
    path,
  ]),
  'image.send': commandWith<
    { image: SessionImage; note: string; yes?: boolean },
    Recorded<Omit<Sent, 'project'>>
  >(({ image, note, yes }) => [
    'image',
    'send',
    '--no-from',
    '--revision',
    image.revision,
    '--profile',
    image.profile,
    ...(note ? [`--note=${note}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    image.session,
    image.path,
  ]),
  'sessions.send': commandWith<
    { id: string; prompt: string; yes?: boolean },
    Recorded<Omit<Sent, 'project'>>
  >(
    // `--no-from`: a person typing here is not a session sending, even when the app itself was
    // started inside a Mesa window. `--yes` answers a guardrail's ask; the app never passes
    // `--force`, so a block is final here.
    ({ id, prompt, yes }) => ['send', '--no-from', ...(yes ? ['--yes'] : []), '--', id, prompt],
  ),
  /** A Structured session's model, effort and mode as its agent confirmed them. */
  'sessions.controls': commandWith<{ id: string }, SessionControls>(({ id }) => [
    'sessions',
    'controls',
    '--',
    id,
  ]),
  /** The current value of each Claude Code /config key named, for the session's folder. */
  'sessions.config': commandWith<{ id: string; keys: string[] }, Record<string, string>>(
    ({ id, keys }) => ['sessions', 'config', '--', id, ...keys],
  ),
  /** Its model and effort changed while it runs, once the agent confirms. */
  'sessions.restartModel': commandWith<
    { id: string; model: string; since: string },
    { model: string }
  >(({ id, model, since }) => ['sessions', 'model', `--restart-since=${since}`, '--', id, model]),
  'sessions.model': commandWith<
    { id: string; model?: string; effort?: string },
    Recorded<SessionControls>
  >(({ id, model, effort }) => [
    'sessions',
    'model',
    ...(effort ? [`--effort=${effort}`] : []),
    '--',
    id,
    ...(model ? [model] : []),
  ]),
  /** Its permission mode changed while it runs, once the agent confirms. */
  'sessions.mode': commandWith<{ id: string; mode: string }, Recorded<SessionControls>>(
    ({ id, mode }) => ['sessions', 'mode', '--', id, mode],
  ),
  /** Its agent stopped mid-turn, as Esc does in a terminal. */
  'sessions.interrupt': commandWith<
    { id: string },
    Recorded<{ session: string; interrupted: true }>
  >(({ id }) => ['interrupt', '--', id]),
  /** A session's chat, its newest `count` replies and the prompts among them (sessionChat). */
  'sessions.chat': commandWith<{ id: string; count: number | 'all' }, SessionChat>(
    ({ id, count }) => ['chat', '--count', String(count), '--', id],
  ),
  'chat.submit': commandWithStdin<
    {
      session: string;
      message: ChatQueued;
      action: 'remind' | 'send' | 'queue' | 'steer' | 'cancel' | 'edit' | 'deliver' | 'convert';
      yes?: boolean;
    },
    Recorded<{ id: string; queue: ChatQueued[]; waiting?: 'paused' }>
  >(
    ({ session }) => ['chat', '--action', '--', session],
    ({ action, message, yes }) => JSON.stringify({ ...message, action, yes }),
  ),
  'chat.attach': commandWithStdin<
    { session: string; name: string; image: boolean; data: string },
    ChatAttachment
  >(
    ({ session }) => ['chat', '--action', '--', session],
    ({ name, image, data }) => JSON.stringify({ action: 'attach', name, image, data }),
  ),
  'chat.assist': commandWithStdin<
    { session: string; action: 'rewrite' | 'summary' | 'aside'; text: string; yes?: boolean },
    { text: string }
  >(
    ({ session }) => ['chat', '--action', '--', session],
    ({ action, text, yes }) => JSON.stringify({ action, text, yes }),
  ),
  'chat.mcp': commandWithStdin<
    { session: string },
    { name: string; source: string; disabled: boolean; status?: string }[]
  >(
    ({ session }) => ['chat', '--action', '--', session],
    () => JSON.stringify({ action: 'mcp' }),
  ),
  'chat.fork': commandWithStdin<
    { session: string; id: string; count: number },
    Recorded<SessionRecord>
  >(
    ({ session, count }) => ['chat', '--action', '--count', String(count), '--', session],
    ({ id }) => JSON.stringify({ action: 'fork', id }),
  ),
  /** The permission or question a waiting session asks (CONTEXT.md, Pending prompt). */
  'sessions.prompt': commandWith<{ id: string }, PendingPrompt>(({ id }) => ['prompt', '--', id]),
  // `--via app` names the app in the receipt; `--prompt` refuses the answer once another waits.
  'sessions.answer': commandWith<
    { id: string; prompt: string; option?: string; text?: string; answers?: QuestionAnswer[] },
    Recorded<Pick<Answered, 'answered' | 'session' | 'prompt' | 'kind' | 'option' | 'answer'>>
  >(({ id, prompt, option, text, answers }) => [
    'answer',
    '--via',
    'app',
    '--prompt',
    prompt,
    ...(text === undefined ? [] : ['--text', text]),
    ...(answers === undefined ? [] : ['--answers', JSON.stringify(answers)]),
    '--',
    id,
    ...(option === undefined ? [] : [option]),
  ]),
  'sessions.extractAsk': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'api',
    'extract',
    '--',
    id,
  ]),
  'sessions.rename': commandWith<{ id: string; name: string }, Recorded<SessionRecord>>(
    ({ id, name }) => ['rename', '--', id, name],
  ),
  'sessions.autoName': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'rename',
    '--auto',
    '--',
    id,
  ]),
  // The app removes an ended session only, so never with --force.
  'sessions.remove': commandWith<
    { id: string; force?: boolean; deleteWorktree?: boolean; deleteBranch?: boolean },
    Recorded<Removed>
  >(({ id, force, deleteWorktree, deleteBranch }) => [
    'rm',
    ...(force ? ['--force'] : []),
    ...(deleteWorktree ? ['--delete-worktree'] : []),
    ...(deleteBranch ? ['--delete-branch'] : []),
    '--',
    id,
  ]),
  // One session gives its mark, several a list of them.
  'sessions.read': commandWith<{ ids: readonly string[] }, Marks>(({ ids }) => [
    'read',
    '--',
    ...ids,
  ]),
  'sessions.unread': commandWith<{ ids: readonly string[] }, Marks>(({ ids }) => [
    'unread',
    '--',
    ...ids,
  ]),
  'sessions.archive': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'archive',
    '--',
    id,
  ]),
  // With `resume`, its conversation reopens as a new session too: `resumed`, when it could.
  'sessions.unarchive': commandWith<
    { id: string; resume?: boolean },
    Recorded<SessionRecord & { resumed?: SessionRecord }>
  >(({ id, resume }) => ['unarchive', ...(resume ? ['--resume'] : []), '--', id]),
  'sessions.archiveEach': commandWith<
    { ids: string[] },
    EachResult<SessionRecord & { warning?: string }>
  >(({ ids }) => ['archive', '--', ...ids]),
  /** The sleep pass (CONTEXT.md, Sleeping session): every session it put to sleep. */
  'sessions.sleep': commandWith<{ shown?: string }, { slept: string[]; warning?: string }>(
    ({ shown }) => ['sleep', ...(shown ? ['--shown', shown] : [])],
  ),
  /** The continue pass (CONTEXT.md, Limited session): what it did with each limited session. */
  'sessions.continueLimited': command<{
    sessions: { session: string; status: string; reason?: string }[];
  }>('sessions', 'continue-limited'),
  'sessions.wake': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'wake',
    '--',
    id,
  ]),
  'sessions.stop': commandWith<{ id: string }, Recorded<SessionRecord & { outcome: StopOutcome }>>(
    ({ id }) => ['stop', '--', id],
  ),
  'sessions.stopDescendants': commandWith<
    { id: string; expected: string[] },
    DescendantResult<{ outcome: StopOutcome; warning?: string }>
  >(({ id, expected }) => ['stop', '--descendants', `--expect=${expected.join(',')}`, '--', id]),
  'sessions.removeDescendants': commandWith<
    { id: string; expected: string[]; deleteWorktree?: boolean; deleteBranch?: boolean },
    DescendantResult<Removed & { warning?: string }>
  >(({ id, expected, deleteWorktree, deleteBranch }) => [
    'rm',
    '--descendants',
    `--expect=${expected.join(',')}`,
    ...(deleteWorktree ? ['--delete-worktree'] : []),
    ...(deleteBranch ? ['--delete-branch'] : []),
    '--',
    id,
  ]),
  /** A Claude Code session switched between Structured and Terminal view (ADR-0029). */
  'sessions.view': commandWith<
    { id: string; view: View; interrupt?: boolean },
    Recorded<SessionRecord & { switched: boolean }>
  >(({ id, view, interrupt }) => [
    'sessions',
    'view',
    ...(interrupt ? ['--interrupt'] : []),
    '--',
    id,
    view,
  ]),
  /** A fresh session's agent swapped in place (CONTEXT.md, Swap). */
  'sessions.swap': commandWith<{ id: string; agent: Agent }, Recorded<SessionRecord>>(
    ({ id, agent }) => ['swap', '--', id, agent],
  ),
  'sessions.resume': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'resume',
    '--',
    id,
  ]),
  /** Every recoverable session resumed, or with `interrupted` only those a restart ended. */
  'sessions.restore': commandWith<{ interrupted?: boolean }, EachResult<SessionRecord>>(
    ({ interrupted }) => ['resume', '--all', ...(interrupted ? ['--interrupted'] : [])],
  ),
  'sessions.fork': commandWith<{ id: string; branch?: string }, Recorded<SessionRecord>>(
    ({ id, branch }) => ['fork', ...(branch ? [`--branch=${branch}`] : []), '--', id],
  ),
  'sessions.dependencies': commandWith<
    { id: string; parent?: string | null; after?: string },
    Recorded<SessionRecord>
  >(({ id, parent, after }) => [
    'dependency',
    ...(parent === undefined ? [] : ['--parent', parent ?? 'none']),
    ...(after === undefined ? [] : ['--after', after]),
    '--',
    id,
  ]),
  'sessions.forceStart': commandWith<{ id: string }, Recorded<SessionRecord>>(({ id }) => [
    'force-start',
    '--',
    id,
  ]),
  'sessions.handoff': commandWith<
    { id: string; note: string; keep: boolean; agent?: string },
    Recorded<{ from: string; to: string; note: string }>
  >(({ id, note, keep, agent }) => [
    'handoff',
    '--note',
    note,
    ...(keep ? ['--keep'] : []),
    ...(agent ? ['--agent', agent] : []),
    '--',
    id,
  ]),
  // Everything a session changed since its base branch, as rows (mesa diff leaves the patch out).
  'sessions.diff': commandWith<
    { id: string; base?: string } & PatchLook,
    Omit<GitBranchDiff, 'patch'>
  >(({ id, base, ...look }) => [
    'diff',
    ...(base ? ['--base', base] : []),
    ...lookArgs(look),
    '--',
    id,
  ]),
  // A session's children, each with its branch, newest report and diff counts.
  'sessions.crew': commandWith<{ id: string }, CrewRow[]>(({ id }) => [
    'sessions',
    '--children',
    '--full',
    '--',
    id,
  ]),
  'sessions.preview': commandWith<
    {
      parent: string;
      project: string;
      workers: string[];
      run?: { id: string; expect: string; check: boolean };
    },
    MergePreview
  >(({ parent, project, workers, run }) => [
    'merge',
    'preview',
    ...(run
      ? ['--id', run.id, '--expect', run.expect, ...(run.check ? ['--check'] : [])]
      : ['--inspect']),
    '--',
    parent,
    project,
    ...workers,
  ]),
  'sessions.cancelPreview': commandWith<
    { parent: string; project: string; id: string },
    { cancelled: boolean }
  >(({ parent, project, id }) => ['merge', 'preview', '--cancel', id, '--', parent, project]),
  // A worker's branch into the checkout of the session it reports to; a conflict is aborted.
  'sessions.merge': commandWith<{ id: string }, Recorded<SessionMerge>>(({ id }) => [
    'merge',
    '--',
    id,
  ]),
  // A project's sessions side by side, in the user's terminal app.
  'sessions.show': commandWith<
    { id: string },
    SessionRecord & {
      alive: boolean;
      instructions: InstructionStatus;
      vault: InstructionStatus;
      decisions: DecisionDeliveryStatus;
    }
  >(({ id }) => ['show', '--full', '--', id]),
  // `--goal=` and `--branch=` hand a value starting with `-` to mesa, which refuses it with its
  // own message; a blank one passes none. `--no-parent`: a person opening one here is not a
  // session starting a child, even when the app itself was started inside a Mesa window.
  'sessions.open': commandWith<
    {
      project?: string;
      general?: boolean;
      agent?: Agent;
      model?: string;
      mode?: 'plan';
      background?: boolean;
      apiAsk?: boolean;
      goal?: string;
      branch?: string;
      /** Its own worktree on a branch Mesa names. */
      worktree?: boolean;
      /** An existing linked worktree to run in. */
      checkout?: string;
      terminal?: boolean;
      /** With `terminal`: a command line the shell runs first. */
      run?: string;
      parent?: string;
      /** The imported item it starts from; `goal` is then its whole goal, as edited. */
      from?: string;
      /** Its additional projects, each in a worktree on its branch (implies `worktree`). */
      with?: readonly string[];
      /** The advisor it asks and checks with, or `none`; unset is its project's. */
      advisor?: string;
      /** What that advisor checks, comma-separated; unset is both. */
      advisorChecks?: string;
    },
    Recorded<SessionRecord>
  >(
    ({
      project,
      general,
      agent,
      model,
      mode,
      background,
      apiAsk,
      goal,
      branch,
      worktree,
      checkout,
      terminal,
      run,
      parent,
      from,
      with: extra,
      advisor,
      advisorChecks,
    }) => [
      'open',
      ...(from ? [`--from=${from}`, '--exact-goal'] : []),
      ...(parent ? ['--parent', parent] : ['--no-parent']),
      ...(agent ? ['--agent', agent] : []),
      ...(model ? [`--model=${model}`] : []),
      ...(mode ? ['--mode', mode] : []),
      ...(background ? ['--background'] : []),
      ...(apiAsk ? ['--api-ask'] : []),
      ...(goal?.trim() ? [`--goal=${goal}`] : []),
      ...(extra ?? []).map((name) => `--with=${name}`),
      ...(branch?.trim() ? [`--branch=${branch.trim()}`] : []),
      ...(worktree ? ['--worktree'] : []),
      ...(checkout ? [`--checkout=${checkout}`] : []),
      ...(advisor ? [`--advisor=${advisor}`] : []),
      ...(advisorChecks ? [`--advisor-checks=${advisorChecks}`] : []),
      ...(terminal ? ['--terminal'] : []),
      ...(run ? [`--run=${run}`] : []),
      ...(general ? ['--general'] : []),
      '--',
      ...(project ? [project] : []),
    ],
  ),
  /** What a share holds, to show before a session starts from it. Its link has its key: on stdin. */
  'share.read': commandWithStdin<{ link: string; host?: string }, SharedSummary>(
    ({ host }) => [
      'share',
      'read',
      '--summary',
      ...(host ? [`--from-host=${host}`] : []),
      '--',
      '-',
    ],
    ({ link }) => link,
  ),
  /** A session that has a share as its context (`mesa open --from-share`), its link on stdin. */
  'sessions.openShared': commandWithStdin<
    {
      /** Where it continues, `GENERAL_PROJECT` too. */
      project: string;
      link: string;
      /** The host the person agreed to read it from, when it is in someone's own bucket. */
      host?: string;
      applyDiff: boolean;
      /** The person was told that the shared project's files are not there. */
      withoutCode: boolean;
    },
    Recorded<SessionRecord>
  >(
    ({ project, host, applyDiff, withoutCode }) => [
      'open',
      '--no-parent',
      '--from-share=-',
      ...(host ? [`--from-host=${host}`] : []),
      ...(applyDiff ? ['--apply-diff'] : []),
      ...(withoutCode ? ['--yes'] : []),
      ...(project === GENERAL_PROJECT ? ['--general'] : ['--', project]),
    ],
    ({ link }) => link,
  ),
  // A worker of `parent` (mesa worker): its task as goal, in a new worktree.
  'sessions.worker': commandWith<
    { project: string; task: string; parent: string } & SessionModel,
    Recorded<SessionRecord>
  >(({ project, task, parent, model, effort }) => [
    'worker',
    '--full',
    '--parent',
    parent,
    ...(model ? [`--model=${model}`] : []),
    ...(effort ? [`--effort=${effort}`] : []),
    '--',
    project,
    task,
  ]),
  // The row's project, which the board read from its folder, so both place it alike.
  'sessions.adopt': commandWith<
    { agentSessionId: string; project?: string },
    Recorded<SessionRecord>
  >(({ agentSessionId, project }) => [
    'adopt',
    ...(project ? ['--project', project] : []),
    '--',
    agentSessionId,
  ]),
  'sessions.history': commandWith<{ project: string }, NativeHistory>(({ project }) => [
    'history',
    '--',
    project,
  ]),
  // The default 30 days, machine-wide.
  'sessions.discover': command<NativeDiscovery>('discover'),
  // One folder registered and the conversations `ids` (from sessions.discover) adopted, without a
  // scan, else its last 30 days by its own scan; `live` reopens its running sessions too.
  'sessions.adoptDiscovered': commandWith<
    { path: string; ids?: readonly string[]; live: boolean },
    Recorded<DiscoveryAdoption>
  >(({ path, ids, live }) => [
    'discover',
    'adopt',
    ...(live ? ['--live'] : []),
    ...(ids ? ['--ids', ids.join(',')] : []),
    '--',
    path,
  ]),
  'sessions.search': commandWith<{ project: string; query: string }, ConversationSearch>(
    ({ project, query }) => ['history', 'search', '--', project, query],
  ),
  'sessions.all': command<TreeRow[]>('sessions', '--all', '--tree', '--full'),
  // The same with the bots' own, for one that left the board.
  'sessions.past': command<TreeRow[]>('sessions', '--all', '--tree', '--bots', '--full'),
};
