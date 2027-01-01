import type { Bot } from '@mesa/core';

/** The bots of one project, or of none, in the sidebar; one group of all when they are not grouped. */
export type BotGroup = { project?: string; bots: Bot[]; folded: boolean };
export type BotOrder = { pinned: Bot[]; groups: BotGroup[] };

/**
 * `bots` as the sidebar shows them: the pinned first, then the rest in their order or, `byProject`,
 * in a group for each project by its name, those with none last. `folded` are the projects of the
 * folded groups, '' for none.
 */
export function botOrder(
  bots: readonly Bot[],
  byProject: boolean,
  folded: readonly string[] = [],
): BotOrder {
  const pinned = bots.filter((bot) => bot.pin !== undefined);
  const rest = bots.filter((bot) => bot.pin === undefined);
  if (!byProject) return { pinned, groups: rest.length ? [{ bots: rest, folded: false }] : [] };
  const groups = new Map<string, Bot[]>();
  for (const bot of rest) {
    const project = bot.project ?? '';
    groups.set(project, [...(groups.get(project) ?? []), bot]);
  }
  return {
    pinned,
    groups: [...groups]
      .sort(([a], [b]) => Number(!a) - Number(!b) || a.localeCompare(b))
      .map(([project, own]) => ({
        project: project || undefined,
        bots: own,
        folded: folded.includes(project),
      })),
  };
}

/** The bots with a row, in order, which the keys 1 to 9 go to. */
export const rowsOf = ({ pinned, groups }: BotOrder) => [
  ...pinned,
  ...groups.flatMap((group) => (group.folded ? [] : group.bots)),
];

/** `bots` with those named `names` pinned, in that order, and no other. */
export const withPins = (bots: readonly Bot[], names: readonly string[]): Bot[] => {
  const pins = names.flatMap((name) => bots.find((bot) => bot.name === name) ?? []);
  return [
    ...pins.map((bot, at) => ({ ...bot, pin: at + 1 })),
    ...bots.filter((bot) => !pins.includes(bot)).map((bot) => ({ ...bot, pin: undefined })),
  ];
};
