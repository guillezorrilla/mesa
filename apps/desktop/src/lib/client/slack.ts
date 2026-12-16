import { commandWith } from './spec';

/** The Slack app bots are asked from (ADR-0040). */
export const slackCommands = {
  'slack.askers.add': commandWith<{ member: string }, { allowed: boolean }>(({ member }) => [
    'slack',
    'askers',
    'add',
    member,
  ]),
};
