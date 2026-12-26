import { warningOf } from '@/components/status/Toast';
import type { CallArgs, CommandName, DataOf } from '../client';
import { useAct } from './useAct';
import { useRun } from './useCommand';

/**
 * A command that changes what the screen shows, one at a time (useAct): `refresh` reads it again
 * whether or not it went well, and a warning in its reply is toasted. Resolves with the reply, or
 * undefined when it failed or another one still ran.
 */
export function useChange(refresh: () => Promise<unknown>) {
  const run = useRun();
  const { act, acting } = useAct();
  const change = async <K extends CommandName>(command: K, ...args: CallArgs<K>) => {
    let done: DataOf<K> | undefined;
    await act(async () => {
      done = await run(command, ...args);
      await refresh();
      return warningOf(done as { warning?: string } | undefined);
    });
    return done;
  };
  return { change, acting };
}
