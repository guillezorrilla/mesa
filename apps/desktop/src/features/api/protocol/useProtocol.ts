import type { ApiConnection, ApiEvent, ApiPair, ApiRequest } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';

type Line = ApiEvent | { type: 'ready' } | { type: 'end'; ok: boolean; reason?: string };
type Run = { closing?: boolean; id?: string; unsubscribe?: () => void };
const lost = 'Lost the local connection. Check the peer before sending again.';

export function useProtocol() {
  const { follow } = usePlatform();
  const current = useRef<Run | undefined>(undefined);
  const [events, setEvents] = useState<ApiEvent[]>([]);
  const [state, setState] = useState<'Ready' | 'Running' | 'Cancelled' | 'Finished' | 'Failed'>(
    'Ready',
  );
  const [error, setError] = useState('');

  useEffect(
    () => () => {
      const run = current.current;
      current.current = undefined;
      run?.unsubscribe?.();
      if (run?.id && !run.closing) void follow.close(run.id).catch(() => {});
    },
    [follow],
  );

  function finish(run: Run, next: 'Cancelled' | 'Finished' | 'Failed', reason = '') {
    if (current.current !== run || run.closing) return;
    run.closing = true;
    run.unsubscribe?.();
    function closed(ok: boolean) {
      if (current.current !== run) return;
      current.current = undefined;
      setState(ok ? next : 'Failed');
      setError(ok ? reason : 'Could not confirm disconnection.');
    }
    if (run.id)
      void follow.close(run.id).then(
        () => closed(true),
        () => closed(false),
      );
    else closed(true);
  }

  async function message(message: string) {
    const run = current.current;
    if (!run?.id || run.closing) return;
    try {
      await follow.write(run.id, JSON.stringify({ message }));
    } catch {
      finish(run, 'Failed', lost);
    }
  }

  async function send(
    request: ApiRequest,
    variables: ApiPair[],
    once: ApiPair[],
    authorization?: Record<string, ApiPair>,
    connection?: ApiConnection,
  ) {
    if (current.current) return;
    const run: Run = {};
    current.current = run;
    setState('Running');
    setEvents([]);
    setError('');
    const fail = () => finish(run, 'Failed', lost);
    try {
      const id = await follow.protocol();
      if (current.current !== run) {
        await follow.close(id);
        return;
      }
      run.id = id;
      let submitted = false;
      const unsubscribe = await follow.onLine(id, (text) => {
        if (current.current !== run || run.closing) return;
        let line: Line;
        try {
          line = JSON.parse(text) as Line;
        } catch {
          fail();
          return;
        }
        if (line.type === 'ready') {
          if (submitted) return;
          submitted = true;
          void follow
            .write(id, JSON.stringify({ request, variables, once, authorization, connection }))
            .catch(fail);
        } else if (line.type === 'end') {
          if (line.ok) finish(run, 'Finished');
          else finish(run, 'Failed', line.reason && line.reason !== 'lost' ? line.reason : lost);
        } else {
          setEvents((previous) => [...previous, line]);
        }
      });
      if (current.current !== run || run.closing) return unsubscribe();
      run.unsubscribe = unsubscribe;
      await follow.ready(id);
    } catch {
      fail();
    }
  }
  return {
    state,
    events,
    error,
    send,
    message,
    cancel: () => {
      if (current.current) finish(current.current, 'Cancelled');
    },
  };
}
