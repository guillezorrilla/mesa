import type { BotWait } from '@mesa/core';
import { nextAt } from '../../when';

/** What `wait` waits for; a time as the other times are said. */
export const waitReason = (wait: BotWait, now: number) =>
  wait.at ? `Waiting until ${nextAt(wait.at, now)}` : wait.reason;

/** What `wait` waits for, with its item and when it expires; once it is over, why the bot is not told yet. */
export function waitWords(wait: BotWait, now: number, paused: boolean) {
  const what = wait.ended
    ? `Over, ${paused ? 'sent once it is resumed' : (wait.held ?? 'about to be sent')}`
    : waitReason(wait, now);
  const item = wait.number ? `, for item #${wait.number}` : '';
  const expires = wait.expiresAt && !wait.ended ? `, expires ${nextAt(wait.expiresAt, now)}` : '';
  return what + item + expires;
}
