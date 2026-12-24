import type { SignInLine } from '@mesa/core';
import { useCallback, useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useLatest } from '@/lib/useLatest';

/** How a sign-in stands: what the machine said last, or that nothing was asked of it. */
export type SignInState =
  | { at: 'idle' | 'starting' | 'installing' | 'checking' }
  | { at: 'page'; url: string; code: string | null; again: boolean }
  | { at: 'failed'; reason: string | null };

/**
 * An agent's sign-in on a machine: `start` runs it, `give` passes on the code the page gave, which is
 * kept nowhere, and `onDone` runs once the machine says it is signed in. It ends with the screen.
 */
export function useSignIn(machine: string, agent: string, onDone: () => Promise<unknown>) {
  const { machines, follow } = usePlatform();
  const [state, setState] = useState<SignInState>({ at: 'idle' });
  const open = useRef<{ id?: string; stop?: () => void; over: boolean }>(undefined);
  const done = useLatest(onDone);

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
    let page = '';
    const heard = (text: string) => {
      if (mine.over) return;
      const line = JSON.parse(text) as SignInLine;
      if (line.type === 'page') {
        page = line.url;
        setState({ at: 'page', url: page, code: line.code, again: false });
      } else if (line.type === 'again')
        setState({ at: 'page', url: page, code: null, again: true });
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
      mine.id = await machines.signIn(machine, agent);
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
