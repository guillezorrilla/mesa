import type { Bot, TreeRow } from '@mesa/core';
import {
  activeSession,
  crewTitle,
  doingNow,
  isInternalSession,
  plainLine,
  recoverable,
  reportedState,
  waitingForInput,
} from '@mesa/core/browser';
import { type BotSession, homeOf } from './useBots';
import { since } from './when';

/** What a bot's badge says, most pressing first. */
export type BotState = 'needs-you' | 'working' | 'failed' | 'paused' | 'idle';

/** How long a worker that finished stays under its bot. */
const JUST_FINISHED_MS = 60 * 60_000;

export type BotActivity = {
  state: BotState;
  /** The row's second line. */
  line: string;
  home?: BotSession;
  /** Its running and just-finished workers, oldest first. */
  workers: BotSession[];
  /** How many of its workers work now. */
  working: number;
  /** When anything of it last happened; none for a bot never started. */
  lastAt?: string;
};

/** What `bot` is doing, from its Home session and the workers under it among `sessions`. */
export function botActivity(bot: Bot, sessions: readonly TreeRow[], now: number): BotActivity {
  const mine = sessions.filter(
    (row): row is BotSession => row.managed && row.bot === bot.name && !isInternalSession(row),
  );
  const home = homeOf(bot.name, mine);
  const workers = mine
    .filter(
      (row) =>
        !row.home &&
        (now - Date.parse(row.lastState.at) < JUST_FINISHED_MS ||
          activeSession(row) ||
          recoverable(row)),
    )
    .sort((a, b) => a.startedAt.localeCompare(b.startedAt));
  const all = home ? [home, ...workers] : workers;
  // A session whose item waits already is one thing to settle, not two.
  const counted = bot.needsYou?.sessions ?? [];
  const asking = all.filter((row) => waitingForInput(row) && !counted.includes(row.id));
  const needs = (bot.needsYou?.count ?? 0) + asking.length;
  const working = workers.filter(atWork).length;
  const times = all.flatMap((row) => [row.lastState.at, row.lastReply?.at ?? '']);
  const lastAt = times.sort().at(-1) || undefined;
  const of = { home, workers, working, lastAt };
  if (needs) return { ...of, state: 'needs-you', line: needsYou(needs, bot) };
  if (working) return { ...of, state: 'working', line: `${working} working` };
  if (home && atWork(home)) return { ...of, state: 'working', line: 'Working' };
  const failed = failure(home, workers);
  if (failed) return { ...of, state: 'failed', line: failed };
  if (bot.paused)
    return { ...of, state: 'paused', line: `Paused since ${since(bot.paused.at, now)}` };
  return { ...of, state: 'idle', line: home ? lastWords(home) : 'Not started yet' };
}

/** Every bot with what it is doing, in their order. */
export const withActivity = (bots: readonly Bot[], sessions: readonly TreeRow[]) => {
  const now = Date.now();
  return bots.map((bot) => ({ bot, activity: botActivity(bot, sessions, now) }));
};

/** The last thing a bot's chat said, or why there is none to show. */
export const lastWords = (home: BotSession | undefined) => {
  if (home?.lastReply) return plainLine(home.lastReply.text);
  // It answers its brief first, so one at rest has said something that no hook brought.
  return home?.agent === 'codex' && home.lastState.state === 'idle'
    ? "Its words could not be read: trust Mesa's hooks at the next Codex start"
    : 'Nothing said yet';
};

/** That a bot waits on the person, with what else the person must know: the sidebar's and the panel's words. */
export const needsYou = (count: number, bot: Bot, working = 0) =>
  [
    `${count} ${count === 1 ? 'needs' : 'need'} you`,
    working > 0 && `${working} working`,
    bot.paused && 'paused',
  ]
    .filter(Boolean)
    .join(', ');

/** The bots that need the person first, the rest in their order. */
export const neediestFirst = <T extends { activity: BotActivity }>(bots: readonly T[]): T[] => {
  const needs = ({ activity }: T) => activity.state === 'needs-you';
  return [...bots.filter(needs), ...bots.filter((each) => !needs(each))];
};

/** How many of its workers a pause would leave running. */
export const runningWorkers = ({ workers }: BotActivity) => workers.filter(activeSession).length;

const atWork = (row: BotSession) => activeSession(row) && row.lastState.state === 'working';

/** What failed: the chat itself, or a worker the chat has said nothing since. */
function failure(home: BotSession | undefined, workers: readonly BotSession[]) {
  if (home?.lastState.state === 'failed') return doingNow(home) ?? 'Its chat failed';
  const handled = home?.lastReply?.at ?? '';
  const worker = workers
    .filter(
      (row) => reportedState(row) === 'failed' && (row.report?.at ?? row.lastState.at) > handled,
    )
    .at(-1);
  return worker && `Failed: ${crewTitle(worker)}`;
}
