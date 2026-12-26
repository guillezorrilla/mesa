import type { Config } from '@mesa/core';
import type { CommandError } from '@/lib/calls/useCommand';

/** Whether a command was refused because the company's settings cannot be used. */
export const unusable = (error: CommandError | undefined) => error?.code === 'managed_invalid';

/** The config's own name of a path `mesa config set` takes another way. */
const STORED: Record<string, string> = { 'vault.capture': 'vaultCapture' };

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

/** Whether the company's rules stop Mesa from asking any agent for a session's name. */
export function noNaming(company: Company | undefined) {
  const agents = company?.value('agents.allowed') as readonly string[] | undefined;
  return (
    company?.value('headless.enabled') === false ||
    (agents !== undefined &&
      !agents.some((agent) => ['claude', 'codex', 'antigravity'].includes(agent)))
  );
}

/** The company, when it has a Managed config on this Mac. */
export function companyOf(config: Decided | undefined): Company | undefined {
  const { managed, managedOnly } = config ?? {};
  if (!managed) return undefined;
  const name = managedOnly?.org?.name;
  return {
    name: name ?? 'your company',
    title: name ?? 'Your company',
    sets: (path) => {
      const own = STORED[path] ?? path;
      return managed.some(
        (key) =>
          own === key ||
          own.startsWith(`${key}.`) ||
          // One of these turns the bypass off, as it would leave them out.
          (own === 'agents.codex.bypass' &&
            ['agents.codex.approvalPolicy', 'agents.codex.sandbox'].includes(key)),
      );
    },
    value: (path) => at(managedOnly, path) ?? at(config, path),
  };
}

/** That the company turned bots off, in one line, when it did. */
export function botsOff(config: Decided | undefined) {
  const company = companyOf(config);
  return company?.value('bots.enabled') === false ? `${company.title} turned bots off.` : undefined;
}

/** Whether Mesa names a session no one has named: neither the person nor the company turned it off. */
export const namesSessions = (config: Config | undefined) =>
  config?.sessions?.autoName === true && !noNaming(companyOf(config));
