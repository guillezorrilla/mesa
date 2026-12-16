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
  const waiting = all.filter(waitingForInput).length;
  const working = workers.filter(atWork).length;
  const times = all.flatMap((row) => [row.lastState.at, row.lastReply?.at ?? '']);
  const lastAt = times.sort().at(-1) || undefined;
  const of = { home, workers, working, lastAt };
  if (waiting)
    return {
      ...of,
      state: 'needs-you',
      line: `${waiting} ${waiting === 1 ? 'needs' : 'need'} you`,
    };
  if (working) return { ...of, state: 'working', line: `${working} working` };
  if (home && atWork(home)) return { ...of, state: 'working', line: 'Working' };
  const failed = failure(home, workers);
  if (failed) return { ...of, state: 'failed', line: failed };
  if (bot.paused)
    return { ...of, state: 'paused', line: `Paused since ${since(bot.paused.at, now)}` };
  const said = home?.lastReply && plainLine(home.lastReply.text);
  return { ...of, state: 'idle', line: said || (home ? 'Nothing said yet' : 'Not started yet') };
}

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

/** A day as a person says it: today, Monday within the week, else its date. */
export function since(at: string, now: number) {
  const day = new Date(at);
  if (day.toDateString() === new Date(now).toDateString()) return 'today';
  return now - day.getTime() < 6 * 24 * 60 * 60_000
    ? day.toLocaleDateString(undefined, { weekday: 'long' })
    : day.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
}
