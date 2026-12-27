import { type MacPath, relativeAgo } from '@mesa/core/phone';
import type { LineEvent, LoggedCall, Redial } from '../../mac/callLog';

/** Which connection closed, for the sentence and the copied calls. */
export const LOST: Record<Redial['lost'], string> = {
  relay: 'the connection to the relay closed',
  direct: 'the direct connection closed',
};

/** Whether the Mac answered this one, its own error included. */
export const isAnswer = (
  event: LineEvent,
): event is LoggedCall & { outcome: 'answered' | 'failed' } =>
  event.kind === 'call' && (event.outcome === 'answered' || event.outcome === 'failed');

/** When a call was over, or a line redialed. */
const endOf = (event: LineEvent) => (event.kind === 'call' ? event.at + event.ms : event.at);

/**
 * A redial, or a call that timed out while the Mac answered no other: with another answered
 * meanwhile the line was fine, and that call is one an older Mac does not know, or a slow one.
 */
const isTrouble = (event: LineEvent, _: number, events: readonly LineEvent[]) =>
  event.kind === 'redial' ||
  (event.outcome === 'timeout' &&
    !events.some(
      (other) => isAnswer(other) && endOf(other) >= event.at && endOf(other) <= endOf(event),
    ));

const reasonOf = (event: LineEvent) =>
  event.kind === 'redial'
    ? LOST[event.lost]
    : `a call got no answer in ${Math.round(event.ms / 1000)} s`;

/** What a redial means until the Mac answers over the new way. */
const REDIALED: Record<Redial['lost'], (name: string, ago: string) => string> = {
  relay: (name, ago) =>
    `The connection to the relay closed (${ago}), so your phone opens a new one to ${name}.`,
  direct: (name, ago) =>
    `The direct connection to ${name} closed (${ago}), so calls go through Mesa's relay.`,
};

const PATHS: Record<MacPath, (name: string) => string> = {
  lan: (name) =>
    `Your phone reaches ${name} on your own network, without going through the internet.`,
  tailscale: (name) => `Your phone reaches ${name} directly, over Tailscale.`,
  relay: (name) =>
    `Your phone can't reach ${name} directly, so calls go through Mesa's relay and take longer.`,
};

/**
 * How the line to the Mac called `name` is doing, in one sentence: what last went wrong among the
 * newest calls and whether it answers since, else what its path means. `events` are newest first.
 */
export function connectionText(
  name: string,
  path: MacPath,
  events: readonly LineEvent[],
  now: number,
): { trouble: boolean; text: string } {
  const index = events.findIndex(isTrouble);
  const trouble = events[index];
  if (!trouble) return { trouble: false, text: PATHS[path](name) };
  const ago = relativeAgo(new Date(endOf(trouble)).toISOString(), now);
  const why = `${reasonOf(trouble)} (${ago}).`;
  if (events.slice(0, index).some(isAnswer))
    return { trouble: false, text: `Reconnected to ${name} after a dead line: ${why}` };
  return {
    trouble: true,
    text:
      trouble.kind === 'redial'
        ? REDIALED[trouble.lost](name, ago)
        : `${name} is not answering: ${why}`,
  };
}
