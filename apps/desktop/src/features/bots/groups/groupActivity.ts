import type { BotGroup, GroupDetail, GroupTurn } from '@mesa/core';
import { waitingForInput } from '@mesa/core/browser';
import { atWork, botActivity, needWords } from '../botActivity';
import { botLabel } from '../botName';
import type { BotSession, Bots } from '../useBots';
import { listed } from './audience';

/** A bot of the group at work: at its turn in this chat, or by itself on what it was handed. */
export type LiveTurn = Omit<GroupTurn, 'session'> & { row?: BotSession; own?: true };

/** Who of `group` works, is next, or asks the person something in a session of its own. */
export function liveTurns(group: BotGroup, bots: Bots): LiveTurn[] {
  const sessions = bots.sessions.filter((row): row is BotSession => row.managed);
  const turns = group.open.map(
    ({ session, ...turn }): LiveTurn => ({
      ...turn,
      row: sessions.find(({ id }) => id === session),
    }),
  );
  const shown = new Set(turns.map(({ row }) => row?.id));
  const others = sessions.filter(
    (row) =>
      !shown.has(row.id) &&
      group.members.includes(row.bot ?? '') &&
      (row.home || row.botChat) &&
      // What is said in another chat of the group shows there.
      (!row.botGroup || row.botGroup === group.chat) &&
      (waitingForInput(row) || atWork(row)),
  );
  return [
    ...turns,
    ...others.map(
      (row): LiveTurn => ({
        bot: row.bot ?? '',
        state: 'running',
        at: row.lastState.at,
        row,
        own: true,
      }),
    ),
  ];
}

/** The item that `bot` has in progress, in words. */
export function itemOf(group: GroupDetail, bot: string) {
  const item = group.items.find((each) => each.bot === bot && each.group === 'inProgress');
  return item && `On #${item.number} ${item.title}`;
}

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
    // One named for its role needs no more words.
    rest: !group.lead
      ? 'No bots left'
      : group.lead === 'lead'
        ? `${members.length} bots`
        : `${botLabel(group.lead)} leads`,
  };
}
