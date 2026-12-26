import type { ItemGroup } from '@mesa/core';

/** Home's groups, in order, by what they hold. */
export const HOME_GROUPS: readonly (readonly [ItemGroup, string])[] = [
  ['needsYou', 'Needs you'],
  ['inProgress', 'In progress'],
  ['planned', 'Planned'],
  ['closed', 'Closed'],
];
