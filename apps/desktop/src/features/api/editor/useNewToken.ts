import type { ApiTokenAsk } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Typed } from './send/useTypedAuth';

type Input = Omit<ApiTokenAsk, 'attempt'>;

/** One token at a time from a provider, held with the request's other typed credentials. */
export function useNewToken(typed: Typed) {
  const call = useCall();
  const attempt = useRef<string>(undefined);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [last, setLast] = useState<{ input: Input; refreshToken: string | null; got: string }>();
  const cancel = () => {
    if (attempt.current) void call('api.cancel', { cancel: attempt.current });
  };
  // Leaving the tab ends the sign-in, so the callback's port is free again.
  useEffect(
    () => () => {
      if (attempt.current) void call('api.cancel', { cancel: attempt.current });
    },
    [call],
  );

  async function get(input: Input) {
    if (attempt.current) return;
    const id = crypto.randomUUID();
    attempt.current = id;
    setBusy(true);
    setError('');
    const reply = await call('api.token', { ...input, attempt: id });
    attempt.current = undefined;
    setBusy(false);
    if (!reply.ok) return setError(reply.error.message);
    const { accessToken, refreshToken, expiresIn } = reply.data;
    typed.receive(accessToken);
    setLast({
      input,
      // A provider that sends no new one means the old one still works.
      refreshToken: refreshToken ?? input.refreshToken ?? null,
      got: expiresIn ? `Token received. It lasts ${expiresIn} seconds.` : 'Token received.',
    });
  }
  const { input, refreshToken } = last ?? {};
  return {
    busy,
    error,
    got: last?.got,
    get: (next: Input) => void get(next),
    cancel,
    refresh:
      input && refreshToken
        ? () => void get({ ...input, grant: 'refreshToken', refreshToken })
        : undefined,
  };
}
