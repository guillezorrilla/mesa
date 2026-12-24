import type { Result } from '@mesa/core';
import type { CallArgs, Client, CommandName, DataOf } from '@/lib/client';

/** What this Mac's own `mesa` answered; one that gave no answer is a failure that says so. */
export const answered = async <T>(call: Promise<Result<T>> | undefined): Promise<Result<T>> =>
  (await call?.catch(() => undefined)) ?? {
    ok: false,
    error: { code: 'internal', message: 'Mesa on this Mac did not answer.' },
  };

/** Asks this Mac's own `mesa`. */
export const askMac = <K extends CommandName>(
  mac: Client | undefined,
  name: K,
  ...args: CallArgs<K>
): Promise<Result<DataOf<K>>> => answered(mac?.call(name, ...args));
