import type { BotItem, ItemGroup } from '@mesa/core';
import type { BotWork } from '../useBotWork';
import { groupShows } from './homeGroups';

/** How many closed items show before the rest is asked for. */
export const NEWEST = 3;

/** The groups of Home that hold items, in its order. */
const GROUPS = ['needsYou', 'inProgress', 'findings', 'planned', 'snoozed', 'closed'] as const;
type HomeItems = Record<(typeof GROUPS)[number], readonly BotItem[]>;

/** The items Home shows, by its groups; `only` leaves the groups the person picked. */
export function homeItems(work: BotWork, only: readonly ItemGroup[]): HomeItems {
  const { items } = work;
  const shows = (group: ItemGroup) => groupShows(only, group);
  const of = (group: 'inProgress' | 'findings' | 'planned') =>
    shows(group) ? (items?.[group] ?? []) : [];
  const open = [...of('inProgress'), ...of('findings'), ...of('planned')];
  const now = (list: readonly BotItem[]) => list.filter(({ snoozedUntil }) => !snoozedUntil);
  return {
    needsYou: shows('needsYou') ? work.waits.items : [],
    inProgress: now(of('inProgress')),
    findings: now(of('findings')),
    planned: now(of('planned')),
    // Put aside, out of sight until asked for.
    snoozed: open.filter(({ snoozedUntil }) => snoozedUntil),
    closed: shows('closed') ? (items?.closed.slice(0, NEWEST) ?? []) : [],
  };
}

/** Their ids in the order they show, which Previous and Next go through. */
export const homeOrder = (shown: HomeItems): string[] =>
  GROUPS.flatMap((group) => shown[group].map(({ id }) => id));
