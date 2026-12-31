import { useEffect, useRef } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation, Turn } from './threads';

/** Starts the session that does an approved task, and takes the person to it. */
export function useStartFix(props: {
  onTurn: (patch: Partial<Turn>) => void;
  onSession: (id: string) => void;
  onError: (message: string) => void;
}) {
  const call = useCall();
  // Not once the person closed or left this chat: the session then starts without taking them to it.
  const here = useRef(false);
  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  return async (at: Omit<Conversation, 'turns'>, task: string) => {
    // A linked checkout is already held by its session. Hand the approved task back to it.
    const opened = at.checkout
      ? undefined
      : await call('sessions.open', {
          project: at.project,
          worktree: true,
          agent: at.runsWith.agent || undefined,
          model: at.runsWith.model || undefined,
          goal: task,
        });
    const done = opened ?? (await call('sessions.send', { id: at.session, prompt: task }));
    if (!done.ok) {
      props.onError(done.error.message);
      return undefined;
    }
    const id = opened?.ok ? opened.data.id : at.session;
    const stayed = here.current;
    props.onTurn({ fix: id });
    if (stayed) props.onSession(id);
    return warningOf(done.data);
  };
}
