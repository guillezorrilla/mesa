import type { SlackAsk, SlackGap, SlackStatus } from '@mesa/core';
import { clock } from '@/lib/time/clock';
import { sameDay, stamp } from '../../../when';

export type ConnectedSlack = Extract<SlackStatus, { connected: true }>;

/** Why mentions are not heard, and whether starting the listener again can help. */
export function deafWords(slack: ConnectedSlack): { why: string; start?: string } | undefined {
  if (slack.listening) return undefined;
  if (slack.stopped?.reason === 'link_disabled')
    return {
      why: 'Socket Mode is off for the app. Turn it on in Slack, then start listening again.',
      start: 'Start again',
    };
  if (slack.stopped)
    return { why: `Listening ended: ${slack.stopped.reason}.`, start: 'Start again' };
  if (!slack.installed)
    return { why: 'Nothing listens for mentions on this Mac.', start: 'Start listening' };
  return { why: 'No connection to Slack now. Mesa keeps trying.' };
}

/** When Slack was not listened to: 9:10 AM to 9:17 AM, with the date of another day. */
export const gapWords = ({ from, to }: SlackGap, now: number) =>
  `${stamp(from, now)} to ${sameDay(from, to) ? clock(to) : stamp(to, now)}`;

const STATE: Record<SlackAsk['state'], readonly [words: string, tone: string]> = {
  queued: ['Waits', 'text-state-waiting'],
  sent: ['On it', 'text-state-working'],
  answered: ['Answered', 'text-muted-foreground'],
  failed: ['Failed', 'text-state-failed'],
};
export const askState = ({ state }: SlackAsk) => STATE[state];

const FAILED: Record<string, string> = {
  'no-answer': 'Its turn ended with no answer',
  'no-bot': 'It named no bot, and there is no default',
  'too-long': 'The question was too long',
  paused: 'The bot was paused',
  'bot-removed': 'The bot was removed',
  'not-an-asker': 'They may not ask any more',
  'asks-off': 'Asks were turned off',
  not_in_channel: 'The app is not in that channel',
  channel_not_found: 'Slack does not know that channel',
};
/** Why an ask failed, as a person says it. */
export const failedWords = ({ error }: SlackAsk) => error && (FAILED[error] ?? error);
