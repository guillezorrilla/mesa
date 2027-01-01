import type { BotLook, BotRuns } from '@mesa/core';

const WHEN = { '4h': 'Every 4 hours', twice: 'Twice a day', morning: 'Each morning', off: 'Off' };

export const lookWhen = ({ every, weekdays }: BotLook) =>
  `${WHEN[every]}${weekdays ? ', weekdays' : ''}`;

const SKIPPED: Record<string, string> = {
  paused: 'it was paused',
  budget: 'it had spent its weekly budget',
  agent: 'its agent cannot be held to reading',
  full: 'five suggestions wait for you',
};

/** A look as the other rows of the Schedule say how a run went. */
export function lookRuns({ next, last, weeklyCost }: BotLook): BotRuns {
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
