import type { BotItem, BotItems, ItemGroup } from '@mesa/core';

/** Home's groups, in order, by what they hold. */
export const HOME_GROUPS: readonly (readonly [ItemGroup, string])[] = [
  ['needsYou', 'Needs you'],
  ['inProgress', 'In progress'],
  ['findings', 'Findings'],
  ['planned', 'Planned'],
  ['closed', 'Closed'],
];
/** The group of the items put aside, out of sight until they are asked for. */
export const SNOOZED = 'Snoozed';

/** Whether a group shows, by those the person picked; with none picked, all do. */
export const groupShows = (only: readonly ItemGroup[], group: ItemGroup) =>
  !only.length || only.includes(group);

/** Every item that is not closed. */
export const openItems = (items: BotItems): BotItem[] => [
  ...items.needsYou,
  ...items.inProgress,
  ...(items.findings ?? []),
  ...items.planned,
];
