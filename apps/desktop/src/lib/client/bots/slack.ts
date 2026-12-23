import type { SlackAsk, SlackAskers, SlackPerson, SlackStatus } from '@mesa/core';
import { command, commandWith, commandWithStdin, type Recorded } from '../spec';

/** The Slack app bots are asked from (ADR-0040). */
export const slackCommands = {
  /** The link that opens Slack with the app filled in, and the same as text to paste there. */
  'slack.manifest': command<{ manifest: string; link: string }>('slack', 'manifest', '--link'),
  /** Asks Slack whether it still takes the token. */
  'slack.status': command<SlackStatus>('slack', 'status'),
  /** Who is in the workspace of a bot token not kept yet, which goes on stdin. */
  'slack.people': commandWithStdin<{ bot: string }, SlackPerson[]>(
    () => ['slack', 'people'],
    ({ bot }) => `${bot}\n`,
  ),
  // Both tokens go on stdin, never in argv.
  'slack.connect': commandWithStdin<
    { me: string; app: string; bot: string },
    Recorded<{ team: { name: string }; listenerError?: string }>
  >(
    ({ me }) => ['slack', 'connect', `--me=${me}`],
    ({ app, bot }) => `${app}\n${bot}\n`,
  ),
  'slack.disconnect': command<Recorded<{ removed: boolean }>>('slack', 'disconnect'),
  /** Starts the listener, or starts it again. */
  'slack.listen': command<unknown>('slack', 'serve', '--install'),
  'slack.askers': command<SlackAskers>('slack', 'askers', 'list'),
  'slack.askers.add': commandWith<{ member: string }, { allowed: boolean }>(({ member }) => [
    'slack',
    'askers',
    'add',
    member,
  ]),
  'slack.askers.remove': commandWith<{ member: string }, { allowed: boolean }>(({ member }) => [
    'slack',
    'askers',
    'remove',
    member,
  ]),
  /** Whether those on the list can ask, or only the person. */
  'slack.switch': commandWith<{ on: boolean }, { asks: boolean }>(({ on }) => [
    'slack',
    'asks',
    on ? 'on' : 'off',
  ]),
  /** Newest first, never the words. */
  'slack.asks': command<SlackAsk[]>('slack', 'asks'),
  /** The bot asked when a mention names none. */
  'slack.default': commandWith<{ bot: string }, { defaultBot: string }>(({ bot }) => [
    'slack',
    'default',
    '--',
    bot,
  ]),
};
