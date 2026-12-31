import type { ApiRequest } from '@mesa/core/browser';

type Hooks = NonNullable<ApiRequest['runnerHooks']>;

function when({ name, equals, unless }: NonNullable<Hooks['skips']>[number]) {
  if (!name) return '';
  if (equals === undefined) return ` ${unless ? 'unless' : 'if'} ${name} is set`;
  return ` ${unless ? 'unless' : 'if'} ${name} is "${equals}"`;
}

/** What decides whether a run sends a request, and where it goes after. */
export const rulesOf = ({ skips = [], jumps = [] }: Hooks) => [
  ...skips.map((rule) => `Skip${when(rule)}`),
  ...jumps.map(
    ({ to, when, unless }) =>
      (to === null ? 'End the row' : `Go to ${to}`) +
      (when ? (unless ? ' unless its condition holds' : ' if its condition holds') : ''),
  ),
];
