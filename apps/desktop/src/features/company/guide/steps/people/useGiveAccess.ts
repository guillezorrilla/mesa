import type { LibraryPerson } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

/** Who can open the library's repository, whom typing finds, and what changes it at the host. */
export function useGiveAccess() {
  const call = useCall();
  const { acting, act } = useAct();
  const access = useCommand('library.access');
  const [typed, setTyped] = useState('');
  const [error, setError] = useState<string>();
  /** An invitation that was not sent yet, with what it means. */
  const [asks, setAsks] = useState<{ who: string; can: 'use' | 'change'; means: string }>();
  const text = typed.trim();
  const settled = useDebouncedValue(text, 250);
  // An address is nobody's name, so nobody is looked for.
  const looks = settled !== '' && !settled.includes('@');
  const found = useCommand('library.find', { text: looks ? settled : '' });
  const there = new Set(access.data?.people.map(({ who }) => who));
  const people = looks && settled === text ? found.data?.people : undefined;
  const type = (value: string) => {
    setTyped(value);
    setError(undefined);
    setAsks(undefined);
  };
  /** Asks the host for one change, and reads who is in again. */
  const change = (ask: () => Promise<string | undefined>) =>
    act(async () => {
      setError(undefined);
      const wrong = await ask();
      if (wrong) setError(wrong);
      await access.refresh();
      return undefined;
    });
  const give = (who: string, can?: 'use' | 'change', yes?: boolean) =>
    change(async () => {
      const given = await call('library.give', { who, can, yes });
      if (!given.ok) return given.error.message;
      if (given.data.given) {
        if (!can || asks) type('');
        return given.data.warning ?? undefined;
      }
      setAsks(given.data);
      return undefined;
    });
  return {
    acting,
    access,
    typed,
    type,
    error,
    asks,
    found: people?.filter(({ who }) => !there.has(who)).slice(0, 4) ?? [],
    add: () => {
      if (text.includes('@')) return void give(text);
      const [first] = (people ?? []) as LibraryPerson[];
      if (first) return void give(first.who);
      if (people)
        setError(
          access.data?.organization
            ? 'Nobody by that name. Try their work email.'
            : 'Nobody on GitHub has that name.',
        );
    },
    give,
    invite: () =>
      asks &&
      void (asks.can === 'change' ? give(asks.who, 'change') : give(asks.who, undefined, true)),
    cancel: () => setAsks(undefined),
    end: (who: string) =>
      change(async () => {
        const ended = await call('library.end', { who });
        return ended.ok ? undefined : ended.error.message;
      }),
  };
}
