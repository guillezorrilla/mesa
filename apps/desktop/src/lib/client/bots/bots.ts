import type {
  Bot,
  BotAvatars,
  BotCheck,
  BotDetail,
  BotEach,
  BotExport,
  BotImportPlan,
  BotPreset,
  BotProactive,
  BotSuggestions,
  BotTemplates,
  BotUsage,
  ChatsClosed,
  FoundChats,
  HandedWork,
  PersonNeed,
  SessionRecord,
} from '@mesa/core';
import type { MonitorSource } from '@mesa/core/browser';
import { command, commandWith, type Recorded } from '../spec';
import type { Asked } from './botWork';

/** A bot's fields as `mesa bots set` takes them: its words, an empty one clearing the field. */
export type BotChange = readonly (readonly [key: string, value: string])[];
const pairs = (change: BotChange) => change.flat();

/** What New bot gives a bot that starts from a template or a suggestion. */
export type BotStart = {
  name: string;
  goal: string;
  avatar?: string;
  project?: string;
  agent?: string;
  model?: string;
  /** The rules to switch on, by name. */
  enable: readonly string[];
  /** Made though something it needs is not connected yet. */
  connectLater: boolean;
};
const start = ({ goal, avatar, project, agent, model, enable, connectLater }: BotStart) => [
  `--goal=${goal}`,
  ...(avatar ? [`--avatar=${avatar}`] : []),
  // Empty is General, which a suggestion's own project must not replace.
  `--project=${project ?? ''}`,
  ...(agent ? [`--agent=${agent}`] : []),
  ...(model ? [`--model=${model}`] : []),
  ...(enable.length ? [`--enable=${enable.join(',')}`] : []),
  ...(connectLater ? ['--connect-later'] : []),
];

const otherProjects = (others: readonly string[] = []) =>
  others.length ? [`--other-projects=${others.join(',')}`] : [];

/** The bots' commands: their records, their settings, and the chat with one. */
export const botsCommands = {
  'bots.list': command<Bot[]>('bots', 'list'),
  /** What waits on the person from every bot, the oldest first. */
  'bots.needs': command<{ needs: PersonNeed[] }>('bots', 'needs'),
  'bots.show': commandWith<{ name: string }, BotDetail>(({ name }) => ['bots', 'show', '--', name]),
  /** The avatars, and the one a new bot of `name` gets. */
  'bots.avatars': commandWith<{ name: string }, BotAvatars>(({ name }) => [
    'bots',
    'avatars',
    `--for=${name}`,
  ]),
  'bots.create': commandWith<
    {
      name: string;
      goal: string;
      avatar?: string;
      project?: string;
      others?: readonly string[];
      agent?: string;
      model?: string;
    },
    Recorded<BotDetail>
  >(({ name, goal, avatar, project, others, agent, model }) => [
    'bots',
    'create',
    `--goal=${goal}`,
    ...otherProjects(others),
    ...(avatar ? [`--avatar=${avatar}`] : []),
    ...(project ? [`--project=${project}`] : []),
    ...(agent ? [`--agent=${agent}`] : []),
    ...(model ? [`--model=${model}`] : []),
    '--',
    name,
  ]),
  /** One with the purpose, the settings and the rules, off, of `like`, for projects of its own. */
  'bots.like': commandWith<
    { name: string; like: string; project?: string; others: readonly string[] },
    Recorded<BotDetail & { skipped: string[] }>
  >(({ name, like, project, others }) => [
    'bots',
    'create',
    `--like=${like}`,
    ...(project ? [`--project=${project}`] : []),
    ...otherProjects(others),
    '--',
    name,
  ]),
  /** The templates, and whether `project` has what each needs. */
  'bots.templates': commandWith<{ project?: string; view?: string }, BotTemplates>(
    ({ project, view }) => [
      'bots',
      'templates',
      ...(view ? [`--view=${view}`] : []),
      ...(project ? [`--project=${project}`] : []),
    ],
  ),
  'bots.createFrom': commandWith<
    BotStart & {
      template: string;
      others?: readonly string[];
      advisorMode?: Bot['advisorMode'];
      advises?: string;
      view?: string;
      defaultsOn?: boolean;
      schedules?: Record<string, string>;
      updateTickets?: boolean;
      watch?: string;
      sources?: MonitorSource[];
      overview?: boolean;
    },
    Recorded<BotDetail>
  >((args) => [
    'bots',
    'create',
    `--template=${args.template}`,
    ...otherProjects(args.others),
    ...(args.advisorMode ? [`--advisor-mode=${args.advisorMode}`] : []),
    ...(args.defaultsOn && !args.enable.length ? ['--enable='] : []),
    ...(args.schedules && Object.keys(args.schedules).length
      ? [`--schedules=${JSON.stringify(args.schedules)}`]
      : []),
    ...(args.updateTickets ? ['--update-tickets'] : []),
    ...(args.overview ? ['--overview=true'] : []),
    ...(args.watch ? [`--watch=${args.watch}`] : []),
    ...(args.sources ? [`--sources=${JSON.stringify(args.sources)}`] : []),
    ...(args.advises !== undefined ? [`--advises=${args.advises}`] : []),
    ...(args.view ? [`--view=${args.view}`] : []),
    ...start(args),
    '--',
    args.name,
  ]),
  /** What a look at the sessions would read and cost, and the suggestions that wait; sends nothing. */
  'bots.suggestions': command<BotSuggestions>('bots', 'suggest', '--dry-run'),
  /** Reads the goals of recent sessions in one headless run. */
  'bots.suggest': command<Recorded<BotSuggestions>>('bots', 'suggest'),
  'bots.accept': commandWith<BotStart & { id: string }, Recorded<BotDetail>>((args) => [
    'bots',
    'suggest',
    'accept',
    `--name=${args.name}`,
    ...start(args),
    '--',
    args.id,
  ]),
  'bots.dismiss': commandWith<{ id: string }, { id: string }>(({ id }) => [
    'bots',
    'suggest',
    'dismiss',
    '--',
    id,
  ]),
  /** When each change would apply and which need the person's yes; changes nothing. */
  'bots.check': commandWith<{ name: string; change: BotChange }, BotCheck>(({ name, change }) => [
    'bots',
    'set',
    '--check',
    '--',
    name,
    ...pairs(change),
  ]),
  /** `widen` is the person's yes to a change that lets the bot do more unasked. */
  'bots.set': commandWith<
    { name: string; change: BotChange; widen?: boolean },
    Recorded<BotDetail & Pick<BotCheck, 'changes' | 'stopped'>>
  >(({ name, change, widen }) => [
    'bots',
    'set',
    ...(widen ? ['--widen'] : []),
    '--',
    name,
    ...pairs(change),
  ]),
  /** Stops its sessions first. */
  'bots.remove': commandWith<{ name: string }, { note: string; warning?: string }>(({ name }) => [
    'bots',
    'remove',
    '--stop',
    '--',
    name,
  ]),
  /** Its Home session, started or woken when it is not running. */
  'bots.chat': commandWith<
    { name: string },
    Recorded<SessionRecord & { home: 'open' | 'woke' | 'started' }>
  >(({ name }) => ['bots', 'chat', '--', name]),
  /** Pins these bots, in this order, and no others. */
  'bots.pins': commandWith<{ names: readonly string[] }, { pinned: string[] }>(({ names }) => [
    'bots',
    'pins',
    ...(names.length ? ['--', ...names] : ['--none']),
  ]),
  /** Each of several bots on its own: what it did, or why not. */
  'bots.pause': commandWith<{ names: readonly string[]; stopWorkers?: boolean }, BotEach>(
    ({ names, stopWorkers }) => [
      'bots',
      'pause',
      ...(stopWorkers ? ['--stop-workers'] : []),
      '--',
      ...names,
    ],
  ),
  'bots.resume': commandWith<{ names: readonly string[] }, BotEach>(({ names }) => [
    'bots',
    'resume',
    '--',
    ...names,
  ]),
  /** Its Home started over; `stop` cuts off a turn. */
  'bots.fresh': commandWith<
    { name: string; stop?: boolean },
    { session: string; warning?: string }
  >(({ name, stop }) => ['bots', 'fresh', ...(stop ? ['--stop'] : []), '--', name]),
  /** A message to its Home as a person sends one, the Home opened first when it is not. */
  'bots.ask': commandWith<{ name: string; text: string }, Asked>(({ name, text }) => [
    'bots',
    'ask',
    '--',
    name,
    text,
  ]),
  /** Its chats and workers with each of these words, in their title or in what was said. */
  'bots.chatsFind': commandWith<{ name: string; search: string }, FoundChats>(
    ({ name, search }) => ['bots', 'chats', `--search=${search}`, '--', name],
  ),
  /** Another chat with it, for one job, given its first message. */
  'bots.chatStart': commandWith<
    { name: string; text: string; title?: string; yes?: boolean },
    { session: string; title: string; warning?: string }
  >(({ name, text, title, yes }) => [
    'bots',
    'chats',
    'start',
    ...(title ? [`--title=${title}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    name,
    text,
  ]),
  /** What it would get with a session or a worktree, and what would stop. */
  'bots.sendPreview': commandWith<{ name: string; task: string }, HandedWork>(({ name, task }) => [
    'bots',
    'send',
    '--preview',
    '--',
    name,
    task,
  ]),
  /**
   * Another chat with it, given a ticket by its id, a pull request by its URL, or a session, whose work
   * goes on there; `stop` names those that work.
   */
  'bots.send': commandWith<
    {
      name: string;
      task: string;
      site?: string;
      note?: string;
      yes?: boolean;
      stop?: readonly string[];
    },
    { session: string; title: string; warning?: string }
  >(({ name, task, site, note, yes, stop }) => [
    'bots',
    'send',
    ...(stop?.length ? [`--stop=${stop.join(',')}`] : []),
    ...(site ? [`--site=${site}`] : []),
    ...(note ? [`--note=${note}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    name,
    task,
  ]),
  /** A separate chat closed, its history kept. */
  'bots.chatClose': commandWith<{ id: string }, { session: string }>(({ id }) => [
    'bots',
    'chats',
    'close',
    '--',
    id,
  ]),
  /** Several at once, each on its own: closed, or why it stays open. */
  'bots.chatsClose': commandWith<{ ids: readonly string[] }, ChatsClosed>(({ ids }) => [
    'bots',
    'chats',
    'close',
    '--',
    ...ids,
  ]),
  // Reads the transcripts first, as `usage.list` does.
  'bots.usage': {
    ...commandWith<{ name: string; days: 1 | 7 | 30 }, BotUsage>(({ name, days }) => [
      'bots',
      'usage',
      `--days=${days}`,
      '--',
      name,
    ]),
    limitMs: 600_000,
  },
  'bots.heartbeat': commandWith<
    { name: string; on: boolean; every?: string },
    { proactive: Record<BotPreset, BotProactive> }
  >(({ name, on, every }) => [
    'bots',
    'heartbeat',
    ...(on && every ? [`--every=${every}`] : []),
    '--',
    name,
    on ? 'on' : 'off',
  ]),
  /** `value` is on or off, or a weekday for the weekly one. */
  'bots.checkin': commandWith<
    { name: string; preset: 'daily' | 'weekly' | 'monthly'; value: string },
    { proactive: Record<BotPreset, BotProactive> }
  >(({ name, preset, value }) => ['bots', 'checkins', `--${preset}=${value}`, '--', name]),
  /** With `check`, what would be in the file and nothing written. */
  'bots.export': commandWith<
    { name: string; out: string; lessons?: string; check?: boolean },
    BotExport
  >(({ name, out, lessons, check }) => [
    'bots',
    'export',
    `--out=${out}`,
    ...(lessons ? [`--lessons=${lessons}`] : []),
    check ? '--check' : '--yes',
    '--',
    name,
  ]),
  'bots.importCheck': commandWith<{ file: string; name?: string; project?: string }, BotImportPlan>(
    (args) => [...importing(args), '--check', '--', args.file],
  ),
  'bots.import': commandWith<
    { file: string; name?: string; project?: string },
    Recorded<BotDetail & { skipped: string[] }>
  >((args) => [...importing(args), '--yes', '--', args.file]),
};

const importing = ({ name, project }: { name?: string; project?: string }) => [
  'bots',
  'import',
  ...(name ? [`--name=${name}`] : []),
  ...(project ? [`--project=${project}`] : []),
];
