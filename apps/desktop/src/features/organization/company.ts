import type { Config } from '@mesa/core';

/** What the company decides on this Mac (CONTEXT.md, Managed config), as `mesa config` says it. */
export type Company = {
  name: string;
  /** Its name at the start of a sentence. */
  title: string;
  /** Whether it sets `path`, a dotted key of the config. */
  sets: (path: string) => boolean;
  /** The value of `path`, one of the keys it sets. */
  value: (path: string) => unknown;
};

export type Decided = Pick<Config, 'managed' | 'managedOnly'>;

const at = (tree: unknown, path: string) =>
  path
    .split('.')
    .reduce<unknown>((node, key) => (node as Record<string, unknown> | undefined)?.[key], tree);

/** The company, when it has a Managed config on this Mac. */
export function companyOf(config: Decided | undefined): Company | undefined {
  const { managed, managedOnly } = config ?? {};
  if (!managed) return undefined;
  const name = managedOnly?.org?.name;
  return {
    name: name ?? 'your company',
    title: name ?? 'Your company',
    sets: (path) => managed.some((key) => path === key || path.startsWith(`${key}.`)),
    value: (path) => at(managedOnly, path) ?? at(config, path),
  };
}
