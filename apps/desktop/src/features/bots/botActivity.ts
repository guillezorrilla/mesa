import type { Bot, TreeRow } from '@mesa/core';
import {
  activeSession,
  checkWords,
  crewTitle,
  doingNow,
  inTrouble,
  isInternalSession,
  plainLine,
  queued,
  recoverable,
  reportedState,
  since,
  waitingForInput,
} from '@mesa/core/browser';
import { type BotSession, chatsOf, closedChat, homeOf, threadsOf } from './useBots';

/** What a bot's badge says, most pressing first. */
export type BotState = 'needs-you' | 'working' | 'failed' | 'paused' | 'idle';

/** How long a worker that finished, or a Slack thread at rest, stays under its bot. */
const JUST_FINISHED_MS = 60 * 60_000;

export type BotActivity = {
  state: BotState;
  /** The row's second line. */
  line: string;
  home?: BotSession;
  /** Its running and just-finished workers, oldest first. */
  workers: BotSession[];
  /** Most recent check of each rule. Older transcripts stay in Chats. */
  checks: BotSession[];
  /** The sessions of its Slack threads that are awake or were just used, the last used first. */
  threads: BotSession[];
  /** Its separate chats that are open, the last used first. */
  chats: BotSession[];
  /** Its workers, separate chats and Slack threads that finished or rest, however long ago, the last used first. */
  rested: BotSession[];
  /** How many of its workers, separate chats and Slack threads work now. */
  working: number;
  /** How many things of it wait on the person. */
  needs: number;
  /** When anything of it last happened; none for a bot never started. */
  lastAt?: string;
};

/** What `bot` is doing, from its Home session, its Slack threads and the workers under them among `sessions`. */
export function botActivity(bot: Bot, sessions: readonly TreeRow[], now: number): BotActivity {
  const mine = sessions.filter(
    (row): row is BotSession => row.managed && row.bot === bot.name && !isInternalSession(row),
  );
  const home = homeOf(bot.name, mine);
  const shows = (row: BotSession) =>
    now - Date.parse(row.lastState.at) < JUST_FINISHED_MS || activeSession(row) || recoverable(row);
  const latest = new Map<string, BotSession>();
  for (const row of mine) {
    if (!row.automation || row.resumedBy) continue;
    const old = latest.get(row.automation.rule);
    // Run IDs are time-ordered ULIDs. Resuming an old check keeps its original run.
    if (
      !old?.automation ||
      old.automation.run < row.automation.run ||
      (old.automation.run === row.automation.run && old.startedAt < row.startedAt)
    ) {
      latest.set(row.automation.rule, row);
    }
  }
  const checks = [...latest.values()].sort((a, b) =>
    (b.automation?.run ?? '').localeCompare(a.automation?.run ?? ''),
  );
  const workers = mine
    .filter(
      (row) =>
        !row.home &&
        !row.slack &&
        !row.botChat &&
        (row.automation ? !row.sleeping && !row.endedAt && !row.resumedBy : shows(row)),
    )
    .sort((a, b) => a.startedAt.localeCompare(b.startedAt));
  // One asleep is in the panel's Chats, as they only grow.
  const threads = threadsOf(bot.name, mine).filter(
    (row) => shows(row) && (!row.sleeping || now - Date.parse(row.lastState.at) < JUST_FINISHED_MS),
  );
  // One closed is in the panel's Chats.
  const chats = chatsOf(bot.name, mine).filter((row) => !closedChat(row));
  const rested = [
    ...mine.filter(
      (row) => !row.home && !row.slack && !row.botChat && !row.automation && !row.resumedBy,
    ),
    ...chats,
    ...threadsOf(bot.name, mine),
  ]
    .filter((row) => !queued(row) && !atWork(row) && !waitingForInput(row))
    .sort((a, b) => b.lastState.at.localeCompare(a.lastState.at));
  // Read in the group, and what it asks the person is the bot's need all the same.
  const grouped = mine.filter((row) => row.botGroup && !row.endedAt);
  const all = [...(home ? [home] : []), ...chats, ...workers, ...threads, ...grouped];
  // A session whose item waits already is one thing to settle, not two.
  const counted = bot.needsYou?.sessions ?? [];
  const asking = all.filter((row) => waitingForInput(row) && !counted.includes(row.id));
  const needs = (bot.needsYou?.count ?? 0) + asking.length;
  const working = [...chats, ...workers, ...threads, ...grouped].filter(atWork).length;
  const times = all.flatMap((row) => [row.lastState.at, row.lastReply?.at ?? '']);
  const lastAt = times.sort().at(-1) || undefined;
  const of = {
    home,
    workers,
    checks,
    threads,
    chats,
    rested,
    working,
    needs,
    lastAt: lastAt ?? checks[0]?.lastState.at,
  };
  if (needs) return { ...of, state: 'needs-you', line: needsYou(needs, bot) };
  if (working) return { ...of, state: 'working', line: `${working} working` };
  if (home && atWork(home)) return { ...of, state: 'working', line: 'Working' };
  // A monitor that is off has no next check to clear what its last one said.
  const watching = checks.filter(
    ({ automation }) => !bot.paused && (bot.monitors?.includes(automation?.rule ?? '') ?? true),
  );
  const failed = failure(home, workers, [...chats, ...threads], watching);
  if (failed) return { ...of, state: 'failed', line: failed };
  if (bot.paused)
    return { ...of, state: 'paused', line: `Paused since ${since(bot.paused.at, now)}` };
  return {
    ...of,
    state: 'idle',
    line: home || checks[0] ? lastWords(home ?? checks[0]) : 'Not started yet',
  };
}

/** The sessions shown for a bot: its Home first, then its separate chats, workers and Slack threads. */
export const sessionsOf = ({ home, chats, workers, threads }: BotActivity): BotSession[] => [
  ...(home ? [home] : []),
  ...chats,
  ...workers,
  ...threads,
];

/** Every bot with what it is doing, in their order. */
export const withActivity = (bots: readonly Bot[], sessions: readonly TreeRow[], now: number) =>
  bots.map((bot) => ({ bot, activity: botActivity(bot, sessions, now) }));

/** The last thing a bot's chat said, or why there is none to show. */
export const lastWords = (home: BotSession | undefined) => {
  if (home?.lastReply) return plainLine(home.lastReply.text);
  // It answers its brief first, so one at rest has said something that no hook brought.
  return home?.agent === 'codex' && home.lastState.state === 'idle'
    ? "Its words could not be read: trust Mesa's hooks at the next Codex start"
    : 'Nothing said yet';
};

/** How many bots or things wait on the person: "1 needs you". */
export const needWords = (count: number) => `${count} ${count === 1 ? 'needs' : 'need'} you`;

/** That a bot waits on the person, with what else the person must know: the sidebar's and the panel's words. */
export const needsYou = (count: number, bot: Bot, working = 0) =>
  [needWords(count), working > 0 && `${working} working`, bot.paused && 'paused']
    .filter(Boolean)
    .join(', ');

/** The bots that need the person first, the rest in their order. */
export const neediestFirst = <T extends { activity: BotActivity }>(bots: readonly T[]): T[] => {
  const needs = ({ activity }: T) => activity.state === 'needs-you';
  return [...bots.filter(needs), ...bots.filter((each) => !needs(each))];
};

/** How many of its workers a pause would leave running. */
export const runningWorkers = ({ workers }: BotActivity) =>
  workers.filter((row) => !row.automation && activeSession(row)).length;

export const atWork = (row: BotSession) => activeSession(row) && row.lastState.state === 'working';

/** What the agent of `row` said it is on, unless that is from before its last answer. */
export const saysNow = (row: BotSession | undefined) =>
  row?.progress &&
  row.progress.at > (row.lastReply?.at ?? '') &&
  row.progress.at > (row.report?.at ?? '')
    ? row.progress.text
    : undefined;

/** What failed: the chat itself, a worker or a check the chat has said nothing since, or another of its chats. */
function failure(
  home: BotSession | undefined,
  workers: readonly BotSession[],
  others: readonly BotSession[],
  checks: readonly BotSession[],
) {
  if (home?.lastState.state === 'failed') return doingNow(home) ?? 'Its chat failed';
  const handled = home?.lastReply?.at ?? '';
  const check = checks.find(({ checked }) => inTrouble(checked) && (checked?.at ?? '') > handled);
  if (check) return `${check.automation?.rule}: ${checkWords(check.checked)}`;
  const worker = workers
    .filter(
      (row) => reportedState(row) === 'failed' && (row.report?.at ?? row.lastState.at) > handled,
    )
    .at(-1);
  const failed = worker ?? others.find((row) => row.lastState.state === 'failed');
  return failed && `Failed: ${crewTitle(failed)}`;
}
