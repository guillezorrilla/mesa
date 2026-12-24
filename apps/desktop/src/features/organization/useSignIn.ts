import type { SignInStatus, TreeRow } from '@mesa/core';
import { createContext, useCallback, useContext, useEffect, useState } from 'react';
import { useSettled, useToast } from '@/components/status/Toast';
import { SIGN_IN_FIRST, useCall, useRun } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/** How often the sign-in is looked at, which also has Mesa check it when that is due. */
const LOOK_MS = 60_000;
/** While the browser is open, so the link and another window's sign-in show soon. */
const WAITING_MS = 2_000;

export type SignIn = {
  status: SignInStatus | undefined;
  /** Whether nothing may start until somebody signs in or the sign-in is checked. */
  locked: boolean;
  /** Whether a sign-in waits for the browser. */
  waiting: boolean;
  busy: boolean;
  /** The sessions that go on whatever becomes of the sign-in. */
  running: number;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  /** Asks the provider now. */
  check: () => Promise<void>;
  signOut: () => Promise<void>;
};

/** The app's one look at the company sign-in; none outside the app. */
export const SignInContext = createContext<SignIn | undefined>(undefined);
export const useSignInContext = () => useContext(SignInContext);

/** The company sign-in (CONTEXT.md), looked at only while the company names a provider. */
export function useSignIn(asked: boolean, sessions: readonly TreeRow[]): SignIn {
  const call = useCall();
  const run = useRun();
  const toast = useToast();
  const settled = useSettled();
  const [status, setStatus] = useState<SignInStatus>();
  const [starting, setStarting] = useState(false);
  const [busy, setBusy] = useState(false);
  const look = useCallback(async () => {
    if (!asked) return setStatus(undefined);
    // A look that fails leaves what is known; Mesa refuses what may not start by itself.
    const result = await call('signIn.status', {});
    if (result.ok) setStatus(result.data);
  }, [asked, call]);
  useEffect(() => void look(), [look]);
  useEffect(() => {
    if (status && !status.locked) settled(SIGN_IN_FIRST);
  }, [status, settled]);
  const waiting = starting || !!status?.waiting;
  useEvery(look, waiting ? WAITING_MS : LOOK_MS);
  const acting = async (act: () => Promise<unknown>) => {
    setBusy(true);
    await act();
    await look();
    setBusy(false);
  };
  return {
    status,
    locked: !!status?.locked,
    waiting,
    busy,
    running: sessions.filter((row) => row.alive).length,
    start: async () => {
      setStarting(true);
      const result = await call('signIn.start');
      if (!result.ok && result.error.code !== 'cancelled') toast(result.error.message);
      await look();
      setStarting(false);
    },
    cancel: () => acting(() => run('signIn.cancel')),
    check: () => acting(() => run('signIn.status', { check: true })),
    signOut: () => acting(() => run('signIn.out')),
  };
}

type Provider = NonNullable<SignInStatus['provider']>;

/** The provider in a sentence; one that was never tried with a real account says so. */
export const providerName = ({ name, tested }: Provider) => `${name}${tested ? '' : ' (untested)'}`;
