import type {
  Advice,
  BotDashboard,
  BotFixes,
  BotGoal,
  BotItem,
  BotItemDetail,
  BotItems,
  BotMilestone,
  BotProposal,
  BotReport,
  ChatAttachment,
  FindingOutcome,
  ItemCommented,
  ItemHanded,
  ItemsChanged,
} from '@mesa/core';
import { commandWith, commandWithStdin, type Recorded } from '../spec';

/** A message to a bot's Home as it was sent. */
export type Asked = { warning?: string /** Why it is not typed yet. */; waiting?: string };
/** What a goal or a milestone can be moved to: the command's word. */
export type GoalMove = 'pause' | 'resume' | 'done' | 'reopen' | 'remove';
/** Where `mesa bots items move` puts an open item. */
export type ItemPlace = 'planned' | 'finding' | 'running';
export type MilestoneFields = { text: string; measure: string; target: string };
const milestoneFlags = ({ text, measure, target }: MilestoneFields) => [
  `--text=${text}`,
  `--measure=${measure}`,
  `--target=${target}`,
];

/** What a bot works on and toward: its items, goals, proposals, reports and dashboard. */
export const botWorkCommands = {
  /** `search` leaves those with each of its words, every closed one included. */
  'bots.items': commandWith<{ name: string; all?: boolean; search?: string }, BotItems>(
    ({ name, all, search }) => [
      'bots',
      'items',
      ...(all ? ['--all'] : []),
      ...(search ? [`--search=${search}`] : []),
      '--',
      name,
    ],
  ),
  /** `files` are paths, each sent as a copy. */
  'bots.itemComment': commandWith<
    { id: string; text: string; files?: readonly string[] },
    ItemCommented
  >(({ id, text, files = [] }) => [
    'bots',
    'items',
    'comment',
    ...files.map((path) => `--file=${path}`),
    '--',
    id,
    text,
  ]),
  /** Keeps a pasted file for a comment to come. */
  'bots.itemAttach': commandWithStdin<
    { id: string; name: string; image: boolean; data: string },
    ChatAttachment
  >(
    ({ id }) => ['bots', 'items', 'attach', '--', id],
    ({ name, image, data }) => JSON.stringify({ name, image, data }),
  ),
  /** To the bot `to`, or with none to the person. */
  'bots.itemHand': commandWith<{ id: string; to?: string; note?: string }, ItemHanded>(
    ({ id, to, note }) => [
      'bots',
      'items',
      'hand',
      to ? `--to=${to}` : '--person',
      ...(note ? [`--note=${note}`] : []),
      '--',
      id,
    ],
  ),
  'bots.item': commandWith<{ id: string }, BotItemDetail>(({ id }) => [
    'bots',
    'items',
    'show',
    '--',
    id,
  ]),
  'bots.itemKind': commandWith<{ id: string; kind: 'finding' | 'planned' }, BotItem>(
    ({ id, kind }) => ['bots', 'items', 'set', '--', id, 'kind', kind],
  ),
  /** `unanswered` ends it though a gate of it waits on an answer, here and in `itemClose`. */
  'bots.itemState': commandWith<{ id: string; state: string; unanswered?: boolean }, BotItem>(
    ({ id, state, unanswered }) => [
      'bots',
      'items',
      'set',
      ...(unanswered ? ['--unanswered'] : []),
      '--',
      id,
      'state',
      state,
    ],
  ),
  /** `of` is the finding a duplicate repeats, which takes over its links and fixes. */
  'bots.itemClose': commandWith<
    { id: string; as: FindingOutcome; reason?: string; of?: string; unanswered?: boolean },
    BotItem
  >(({ id, as, reason, of, unanswered }) => [
    'bots',
    'items',
    'close',
    `--as=${as}`,
    ...(reason ? [`--reason=${reason}`] : []),
    ...(of ? [`--of=${of}`] : []),
    ...(unanswered ? ['--unanswered'] : []),
    '--',
    id,
  ]),
  /** Asks the bot to check one finding now. */
  'bots.itemCheck': commandWith<{ id: string }, Asked>(({ id }) => [
    'bots',
    'items',
    'check',
    '--',
    id,
  ]),
  /** Put aside for `days`, or back now with none. */
  'bots.itemsSnooze': commandWith<{ ids: readonly string[]; days?: number }, ItemsChanged>(
    ({ ids, days }) => ['bots', 'items', 'snooze', days ? `--days=${days}` : '--off', '--', ...ids],
  ),
  'bots.itemsMove': commandWith<{ ids: readonly string[]; to: ItemPlace }, ItemsChanged>(
    ({ ids, to }) => ['bots', 'items', 'move', '--', to, ...ids],
  ),
  /** Closed as done, or with a `reason` as cancelled; `unanswered` closes one that asks something too. */
  'bots.itemsClose': commandWith<
    { ids: readonly string[]; reason?: string; unanswered?: boolean },
    ItemsChanged
  >(({ ids, reason, unanswered }) => [
    'bots',
    'items',
    'close',
    ...(reason ? [`--reason=${reason}`] : []),
    ...(unanswered ? ['--unanswered'] : []),
    '--',
    ...ids,
  ]),
  /** `session` works on the finding's fix. */
  'bots.itemFix': commandWith<{ id: string; session: string }, BotItem>(({ id, session }) => [
    'bots',
    'items',
    'fix',
    '--',
    id,
    session,
  ]),
  /** Asks the forge what became of the pull requests that fix its findings. */
  'bots.itemFixes': commandWith<{ name: string }, BotFixes>(({ name }) => [
    'bots',
    'items',
    'fixes',
    '--',
    name,
  ]),
  /** The person has seen what happened to it. */
  'bots.itemSeen': commandWith<{ id: string }, BotItem>(({ id }) => [
    'bots',
    'items',
    'seen',
    '--',
    id,
  ]),
  /** Ends a wait with nothing sent to the bot. */
  'bots.waitCancel': commandWith<{ name: string; id: string }, { cancelled: string }>(
    ({ name, id }) => ['bots', 'waits', 'cancel', '--', name, id],
  ),
  /** The settled ones too. */
  'bots.proposals': commandWith<{ name: string }, BotProposal[]>(({ name }) => [
    'bots',
    'proposals',
    '--all',
    '--',
    name,
  ]),
  /** What an advisor was asked and said, newest first. */
  'advisor.log': commandWith<{ name: string }, Advice[]>(({ name }) => [
    'advisor',
    'log',
    '--',
    name,
  ]),
  /** A pull request may take no words: the person dealt with it. */
  'advisor.answer': commandWith<
    { id: string; answer?: string; because?: string },
    Recorded<Advice>
  >(({ id, answer, because }) => [
    'advisor',
    'answer',
    ...(because ? [`--because=${because}`] : []),
    '--',
    id,
    ...(answer ? [answer] : []),
  ]),
  'advisor.correct': commandWith<{ id: string; correction: string }, Recorded<Advice>>(
    ({ id, correction }) => ['advisor', 'correct', '--', id, correction],
  ),
  /** `widen` is the person's yes to one that lets the bot do more unasked. */
  'bots.apply': commandWith<{ id: string; widen?: boolean }, Recorded<BotProposal>>(
    ({ id, widen }) => ['bots', 'apply', ...(widen ? ['--widen'] : []), '--', id],
  ),
  'bots.decline': commandWith<{ id: string }, BotProposal>(({ id }) => [
    'bots',
    'decline',
    '--',
    id,
  ]),
  'bots.undo': commandWith<{ id: string }, Recorded<BotProposal>>(({ id }) => [
    'bots',
    'undo',
    '--',
    id,
  ]),
  'bots.askAgain': commandWith<{ id: string }, BotProposal>(({ id }) => [
    'bots',
    'ask-again',
    '--',
    id,
  ]),
  'bots.goalAdd': commandWith<{ name: string; text: string }, { goal: BotGoal }>(
    ({ name, text }) => ['bots', 'goals', 'add', '--', name, text],
  ),
  'bots.goalEdit': commandWith<{ name: string; id: string; text: string }, { goal: BotGoal }>(
    ({ name, id, text }) => ['bots', 'goals', 'edit', '--', name, id, text],
  ),
  'bots.goalMove': commandWith<{ name: string; id: string; to: GoalMove }, { goal: BotGoal }>(
    ({ name, id, to }) => ['bots', 'goals', to, '--', name, id],
  ),
  'bots.milestoneAdd': commandWith<
    { name: string; goal: string } & MilestoneFields,
    { milestone: BotMilestone }
  >(({ name, goal, text, measure, target }) => [
    'bots',
    'milestones',
    'add',
    `--measure=${measure}`,
    ...(target ? [`--target=${target}`] : []),
    '--',
    name,
    goal,
    text,
  ]),
  'bots.milestoneEdit': commandWith<
    { name: string; id: string } & MilestoneFields,
    { milestone: BotMilestone }
  >(({ name, id, ...fields }) => [
    'bots',
    'milestones',
    'edit',
    ...milestoneFlags(fields),
    '--',
    name,
    id,
  ]),
  'bots.milestoneMove': commandWith<
    { name: string; id: string; to: GoalMove },
    { milestone: BotMilestone }
  >(({ name, id, to }) => ['bots', 'milestones', to, '--', name, id]),
  'bots.reports': commandWith<{ name: string }, BotReport[]>(({ name }) => [
    'bots',
    'reports',
    '--',
    name,
  ]),
  'bots.dashboard': commandWith<{ name: string }, BotDashboard>(({ name }) => [
    'bots',
    'dashboard',
    '--',
    name,
  ]),
  'bots.dashboardKeep': commandWith<{ name: string }, Recorded<BotDashboard>>(({ name }) => [
    'bots',
    'dashboard',
    'keep',
    '--',
    name,
  ]),
  'bots.dashboardDiscard': commandWith<{ name: string }, Recorded<BotDashboard>>(({ name }) => [
    'bots',
    'dashboard',
    'discard',
    '--',
    name,
  ]),
};
