import type { Result } from '@mesa/core';
import type { CallArgs, Client, CommandName, DataOf } from '@/lib/client';

/** Asks this Mac's own `mesa`; one that gave no answer is a failure that says so. */
export const askMac = async <K extends CommandName>(
  mac: Client | undefined,
  name: K,
  ...args: CallArgs<K>
): Promise<Result<DataOf<K>>> =>
  (await mac?.call(name, ...args).catch(() => undefined)) ?? {
    ok: false,
    error: { code: 'internal', message: 'Mesa on this Mac did not answer.' },
  };
