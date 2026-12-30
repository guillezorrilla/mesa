import type {
  ApiAuthorization,
  ApiConnection,
  ApiEvent,
  ApiPair,
  ApiRequest,
} from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';

type Line = ApiEvent | { type: 'ready' } | { type: 'end'; ok: boolean; reason?: string };
type Run = { closing?: boolean; id?: string; unsubscribe?: () => void };
const lost = 'Lost the local connection. Check the peer before sending again.';

export function useProtocol(confirmOrigin: () => void) {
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
      if (!run) return;
      current.current = undefined;
      // KeptScreen stops effects while hidden but retains the visible run status.
      setState('Cancelled');
      run.unsubscribe?.();
      if (run.id && !run.closing) void follow.close(run.id).catch(() => {});
    },
    [follow],
  );

  function finish(run: Run, next: 'Ready' | 'Cancelled' | 'Finished' | 'Failed', reason = '') {
    if (current.current !== run || run.closing) return;
    run.closing = true;
    run.unsubscribe?.();
    function closed(ok: boolean) {
      if (current.current !== run) return;
      current.current = undefined;
      setState(ok ? next : 'Failed');
      setError(ok ? reason : 'Could not confirm disconnection.');
      if (ok && next === 'Ready') confirmOrigin();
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
    authorization?: ApiAuthorization,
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
          else if (line.reason === 'confirm_origin') finish(run, 'Ready');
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
  let connected = false;
  for (const event of events) {
    if (event.type === 'connected' || event.type === 'closed')
      connected = event.type === 'connected';
  }
  return {
    connected,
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
