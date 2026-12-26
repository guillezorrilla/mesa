import type { SignInLine } from '@mesa/core';
import { useCallback, useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { MachineHost } from '@/lib/bridge/platform';
import { useLatest } from '@/lib/useLatest';
import { useHold } from '../dialog/useHold';

/** How a sign-in stands: what the machine said last, or that nothing was asked of it. */
export type SignInState =
  | { at: 'idle' | 'starting' | 'installing' | 'checking' }
  | { at: 'page'; url: string; code: string | null; again: boolean }
  | {
      at: 'token';
      url: string;
      scopes: string[];
      uses: string[];
      again: boolean;
      /** The permission the last one did not have. */
      lacks?: string | null | undefined;
    }
  | { at: 'choose'; names: string[] }
  | { at: 'failed'; reason: string | null };

/**
 * A sign-in on a machine, which `run` starts: `give` passes on the code the page gave, which this Mac
 * keeps nowhere, and `onDone` runs once the machine says it is signed in. It ends with the screen.
 */
export function useSignIn(
  run: (machines: MachineHost) => Promise<string>,
  onDone: () => Promise<unknown>,
) {
  const { machines, follow } = usePlatform();
  const [state, setState] = useState<SignInState>({ at: 'idle' });
  const open = useRef<{ id?: string; stop?: () => void; over: boolean }>(undefined);
  const done = useLatest(onDone);
  useHold(state.at !== 'idle' && state.at !== 'failed' && 'asks');

  const end = useCallback(() => {
    const running = open.current;
    open.current = undefined;
    if (!running) return;
    running.over = true;
    running.stop?.();
    if (running.id) void follow.close(running.id);
  }, [follow]);
  useEffect(() => end, [end]);

  const start = async () => {
    end();
    const mine: NonNullable<typeof open.current> = { over: false };
    open.current = mine;
    setState({ at: 'starting' });
    /** What it asked for last, and asks for again when it did not take the answer. */
    let asked: SignInState = { at: 'starting' };
    const ask = (next: SignInState) => {
      asked = next;
      setState(next);
    };
    const heard = (text: string) => {
      if (mine.over) return;
      const line = JSON.parse(text) as SignInLine;
      if (line.type === 'page') ask({ at: 'page', url: line.url, code: line.code, again: false });
      else if (line.type === 'token')
        ask({ at: 'token', url: line.url, scopes: line.scopes, uses: line.uses, again: false });
      else if (line.type === 'choose') ask({ at: 'choose', names: line.names });
      else if (line.type === 'again')
        setState(
          asked.at === 'token'
            ? { ...asked, again: true, lacks: line.lacks }
            : asked.at === 'page'
              ? { ...asked, again: true }
              : asked,
        );
      else if (line.type !== 'end') setState({ at: line.type });
      else {
        end();
        setState(line.ok ? { at: 'checking' } : { at: 'failed', reason: line.reason });
        // Still here after the machine was read again: it does not show as signed in.
        if (line.ok)
          void done
            .current()
            .then(() => open.current || setState({ at: 'failed', reason: 'unseen' }));
      }
    };
    try {
      mine.id = await run(machines);
      mine.stop = await follow.onLine(mine.id, heard);
      // Left while it started.
      if (mine.over) {
        mine.stop();
        await follow.close(mine.id);
        return;
      }
      await follow.ready(mine.id);
    } catch {
      if (!mine.over) setState({ at: 'failed', reason: 'lost' });
      end();
    }
  };
  const give = (code: string) => {
    const id = open.current?.id;
    if (!id) return;
    setState({ at: 'checking' });
    follow
      .write(id, JSON.stringify({ code }))
      .catch(() => setState({ at: 'failed', reason: 'lost' }));
  };
  return { state, start: () => void start(), give };
}
