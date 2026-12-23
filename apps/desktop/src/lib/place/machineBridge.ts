import type { Bridge } from '../client';

const LOCAL = /^https?:\/\/(localhost|127\.\d+\.\d+\.\d+|0\.0\.0\.0|\[::1?\])(?=[:/?#]|$)/i;

/** Why a page a machine serves to itself does not open here; none for any other page. */
export const notReached = (url: string, machine: string) =>
  LOCAL.test(url)
    ? `This page is served on ${machine} for itself, so it does not open here.`
    : undefined;

const refused = (message: string) => ({ ok: false, error: { code: 'usage', message } });

/**
 * The bridge to a machine. What opens something in front of the person is not for the machine: a
 * link opens on the Mac, and an editor or Obsidian says why it does not. `answered` runs after
 * each good answer.
 */
export function machineBridge(
  machine: string,
  there: Bridge,
  mac: Bridge,
  answered: () => void,
): Bridge {
  return async (args, stdin) => {
    const [, group, verb] = args;
    if (group === 'browser' && verb === 'external') {
      const why = notReached(args.at(-1) ?? '', machine);
      return why ? refused(why) : mac(args, stdin);
    }
    if (group === 'files' && verb === 'open')
      return refused(`This file is on ${machine}, so an editor here cannot open it.`);
    if (group === 'vault' && verb === 'open')
      return refused(
        `This vault is on ${machine}, so Obsidian here cannot open it. Settings, Machines says where this Mac's copy is.`,
      );
    const reply = await there(args, stdin);
    if ((reply as { ok?: boolean } | null)?.ok) answered();
    return reply;
  };
}
