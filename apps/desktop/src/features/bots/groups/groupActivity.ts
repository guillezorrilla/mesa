import type { BotGroup } from '@mesa/core';
import { botActivity, needWords } from '../botActivity';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { listed } from './audience';

/** What the bots of a group are doing, each, and in one line. */
export function groupActivity(group: BotGroup, bots: Bots, now: number) {
  const members = group.members.flatMap((name) => {
    const bot = bots.named(name);
    return bot ? [{ bot, activity: botActivity(bot, bots.sessions, now) }] : [];
  });
  const needs = members.reduce((sum, { activity }) => sum + activity.needs, 0);
  const turns = group.open.filter(({ state }) => state !== 'waiting').map(({ bot }) => bot);
  const working = members
    .filter(({ bot, activity }) => activity.state === 'working' || turns.includes(bot.name))
    .map(({ bot }) => bot.name);
  const verb = working.length > 1 ? 'are' : 'is';
  return {
    members,
    needs,
    working,
    line: needs
      ? needWords(needs)
      : working.length
        ? `${listed(working)} ${verb} working`
        : undefined,
    rest: group.lead ? `${botLabel(group.lead)} leads` : 'No bots left',
  };
}
