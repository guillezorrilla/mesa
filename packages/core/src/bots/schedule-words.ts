import { shortAgo } from '../lib/ago.js';
import { nextAt } from '../lib/when.js';
import type { SessionRecord } from '../sessions/record/record.js';
import type { BotPreset, BotRuns, BotWait } from './bots.js';
import type { BotLook } from './look.js';

// What a bot's Schedule says, the same on the desktop and the phone: what each rule is called, when it
// runs next and how its last run went, what the bot waits for, and when it looks around. Pure.

/** What a bot does by itself is called. */
export const PRESETS: Record<BotPreset, string> = {
  heartbeat: 'Heartbeat',
  daily: 'Daily check-in',
  weekly: 'Weekly check-in',
  monthly: 'Monthly check-in',
};

type Run = NonNullable<BotRuns['last']>;

/** How a run ended, in a word. */
export const ENDS: Record<Run['status'], string> = {
  pending: 'waits for your yes',
  queued: 'waits',
  running: 'running',
  done: 'done',
  failed: 'failed',
  cancelled: 'cancelled',
  skipped: 'skipped',
};

type Checked = SessionRecord['checked'] | null;

/** Whether a monitor check did not do its work: it failed, or a source could not be read. */
export const inTrouble = (checked: Checked) => Boolean(checked?.failed || checked?.blocked);

/** How a monitor check went, in one line; undefined when it recorded nothing. */
export const checkWords = (checked: Checked) => {
  if (!checked) return undefined;
  if (checked.failed) return `Failed: ${checked.text}`;
  if (checked.blocked) {
    const unread = `Could not read ${checked.blocked}`;
    return checked.found ? `${checked.text} ${unread}` : unread;
  }
  return checked.text;
};

/** How a run went: what its check found, else its end and why. */
export const wentWords = ({ status, reason, checked }: Run) =>
  checkWords(checked) ?? [ENDS[status], reason].filter(Boolean).join(', ');

/** When a rule runs next, or that its bot is paused, and how its last run went, in one line. */
export const runWords = (
  { next, last }: Pick<BotRuns, 'next' | 'last'>,
  now: number,
  paused = false,
) =>
  [
    paused
      ? 'Paused: nothing runs until you resume the bot.'
      : next && `Next ${nextAt(next, now)}.`,
    last ? `Last ${shortAgo(last.at, now)}: ${wentWords(last)}` : 'Not run yet',
  ]
    .filter(Boolean)
    .join(' ');

type ShownWait = Pick<BotWait, 'at' | 'reason' | 'ended' | 'held' | 'number' | 'expiresAt'>;

/** What `wait` waits for; a time as the other times are said. */
export const waitReason = (wait: Pick<BotWait, 'at' | 'reason'>, now: number) =>
  wait.at ? `Waiting until ${nextAt(wait.at, now)}` : wait.reason;

/** What `wait` waits for, with its item and when it expires; once it is over, why the bot is not told yet. */
export function waitWords(wait: ShownWait, now: number, paused: boolean) {
  const what = wait.ended
    ? `Over, ${paused ? 'sent once it is resumed' : (wait.held ?? 'about to be sent')}`
    : waitReason(wait, now);
  const item = wait.number ? `, for item #${wait.number}` : '';
  const expires = wait.expiresAt && !wait.ended ? `, expires ${nextAt(wait.expiresAt, now)}` : '';
  return what + item + expires;
}

const WHEN = { '4h': 'Every 4 hours', twice: 'Twice a day', morning: 'Each morning', off: 'Off' };

export const lookWhen = ({ every, weekdays }: Pick<BotLook, 'every' | 'weekdays'>) =>
  `${WHEN[every]}${weekdays ? ', weekdays' : ''}`;

const SKIPPED: Record<string, string> = {
  paused: 'it was paused',
  budget: 'it had spent its weekly budget',
  agent: 'its agent cannot be held to reading',
  full: 'five suggestions wait for you',
};

/** A look as the other rows of the Schedule say how a run went. */
export function lookRuns({
  next,
  last,
  weeklyCost = null,
}: Pick<BotLook, 'next' | 'last'> & Partial<Pick<BotLook, 'weeklyCost'>>): BotRuns {
  if (!last) return { next, last, weeklyCost };
  const { at, outcome, reason = '', unread } = last;
  const words = {
    found: 'it found next steps',
    nothing: 'nothing new waits',
    skipped: SKIPPED[reason] ?? reason,
    failed: reason,
  }[outcome];
  const status = outcome === 'skipped' || outcome === 'failed' ? outcome : 'done';
  const missed = unread?.length ? `${words}. Could not read ${unread.join('; ')}` : words;
  return { next, last: { at, status, reason: missed }, weeklyCost };
}
