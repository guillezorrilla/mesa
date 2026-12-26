import type { BotEach } from '@mesa/core';
import { useToast } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** What pausing or resuming one of them came to, in words. */
export const eachSaid = (each: BotEach['items'][number], done: string) =>
  each.ok ? done : `Not ${done.toLowerCase()}: ${each.error.message}`;

/** Pauses or resumes one bot and reads the bots again; a refusal is toasted. */
export function usePauses(bots: Bots) {
  const run = useRun();
  const toast = useToast();
  const told = async (reply: BotEach | undefined, done: string) => {
    if (!reply) return false;
    const refused = reply.items.find((each) => !each.ok);
    if (refused) toast(`${botLabel(refused.name)}: ${eachSaid(refused, done)}`);
    await bots.refresh();
    return !refused;
  };
  return {
    pause: async (name: string, stopWorkers: boolean) =>
      told(await run('bots.pause', { names: [name], stopWorkers }), 'Paused'),
    resume: async (name: string) => told(await run('bots.resume', { names: [name] }), 'Resumed'),
  };
}
