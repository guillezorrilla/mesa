import type {
  ApiAuthorization,
  ApiConnection,
  ApiEvent,
  ApiPair,
  ApiRequest,
} from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';

type Line = ApiEvent | { type: 'ready' } | { type: 'end'; ok: boolean; reason?: string };
type Run = {
  opening: Promise<string>;
  qos1: boolean;
  closing?: boolean;
  id?: string;
  unsubscribe?: () => void;
};
const lost = 'Lost the local connection. Check the peer before sending again.';

export function useProtocol(confirmOrigin: () => void) {
  const { follow } = usePlatform();
  const current = useRef<Run | undefined>(undefined);
  const [events, setEvents] = useState<ApiEvent[]>([]);
  const [state, setState] = useState<
    'Ready' | 'Running' | 'Stopping' | 'Cancelled' | 'Finished' | 'Failed'
  >('Ready');
  const [pendingAck, setPendingAck] = useState(false);
  const [error, setError] = useState('');

  function finish(run: Run, next: 'Ready' | 'Cancelled' | 'Finished' | 'Failed', reason = '') {
    if (current.current !== run || run.closing) return;
    run.closing = true;
    setState('Stopping');
    run.unsubscribe?.();
    function closed(ok: boolean) {
      if (current.current !== run) return;
      current.current = undefined;
      setState(ok ? next : 'Failed');
      setError(ok ? reason : 'Could not confirm disconnection.');
      if (ok && next === 'Ready') confirmOrigin();
    }
    // A cancel during startup must also wait for the eventual process to close.
    void run.opening
      .then(
        (id) => follow.close(id),
        () => {},
      )
      .then(
        () => closed(true),
        () => closed(false),
      );
  }

  function cancel() {
    if (current.current) finish(current.current, 'Cancelled');
  }

  // KeptScreen stops effects on hide. Keep the same close barrier as an explicit cancel.
  const cancelOnHide = useEffectEvent(cancel);
  useEffect(() => () => cancelOnHide(), []);

  async function message(message: string) {
    const run = current.current;
    if (!run?.id || run.closing || pendingAck) return;
    if (run.qos1) setPendingAck(true);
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
    const run: Run = {
      opening: Promise.resolve().then(() => follow.protocol()),
      qos1: request.client?.kind === 'MQTT' && request.client.qos === 1,
    };
    setPendingAck(false);
    current.current = run;
    setState('Running');
    setEvents([]);
    setError('');
    const fail = () => finish(run, 'Failed', lost);
    try {
      const id = await run.opening;
      if (current.current !== run || run.closing) return;
      run.id = id;
      let submitted = false;
      let sawConnection = false;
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
          if (run.qos1 && request.body) setPendingAck(true);
          void follow
            .write(id, JSON.stringify({ request, variables, once, authorization, connection }))
            .catch(fail);
        } else if (line.type === 'end') {
          // The CLI emits connected before publishing. A lost stream can miss that event.
          if (!sawConnection && !line.ok && line.reason && line.reason !== 'lost')
            setPendingAck(false);
          if (line.ok) finish(run, 'Finished');
          else if (line.reason === 'confirm_origin') finish(run, 'Ready');
          else finish(run, 'Failed', line.reason && line.reason !== 'lost' ? line.reason : lost);
        } else {
          if (line.type === 'connected') {
            sawConnection = true;
            if (line.pendingAck !== undefined) setPendingAck(line.pendingAck);
          }
          if (line.type === 'puback') setPendingAck(false);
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
    pendingAck,
    state,
    events,
    error,
    send,
    message,
    cancel,
  };
}
