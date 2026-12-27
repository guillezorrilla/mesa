import type { DecisionStatus, ScopedContext } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

/**
 * One session's decision assistance, read when its details open: its status, or why it could not be
 * read, the switch that turns it off for this session, and a preview of its scoped context.
 */
export function useSessionDecisions(session: string) {
  const call = useCall();
  const [status, setStatus] = useState<DecisionStatus>();
  const [error, setError] = useState<string>();
  const [preview, setPreview] = useState<{ context?: ScopedContext; error?: string }>();
  const [source, setSource] = useState<ScopedContext['sources'][number]>();
  const [acting, setActing] = useState(false);
  const read = useCallback(
    () =>
      call('decisions.status', { session }).then((result) => {
        if (result.ok) {
          setStatus(result.data);
          setError(undefined);
        } else setError(result.error.message);
      }),
    [call, session],
  );
  useEffect(() => {
    void read();
  }, [read]);
  const begin = () => {
    setPreview(undefined);
    setSource(undefined);
    setActing(true);
  };
  const setOn = (on: boolean) => {
    begin();
    void call('decisions.setOff', { session, off: !on })
      .then((result) => (result.ok ? read() : setError(result.error.message)))
      .finally(() => setActing(false));
  };
  const showPreview = () => {
    begin();
    void call('decisions.context', { session })
      .then((result) => {
        setPreview(result.ok ? { context: result.data } : { error: result.error.message });
        return read();
      })
      .finally(() => setActing(false));
  };
  return { status, error, preview, acting, setOn, showPreview, source, setSource };
}
