import type { DecisionStatus, ScopedContext } from '@mesa/core';
import { useCallback, useEffect, useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';

type Source = ScopedContext['sources'][number];

/**
 * One session's decision assistance, read when its details open: its status, or why it could not be
 * read, the switch that turns it off for this session, and a preview of its scoped context.
 */
export function useSessionDecisions(session: string) {
  const call = useCall();
  const [status, setStatus] = useState<DecisionStatus>();
  const [error, setError] = useState<string>();
  const [preview, setPreview] = useState<{
    context?: Omit<ScopedContext, 'evaluation'>;
    local?: boolean;
    error?: string;
  }>();
  const [source, setSource] = useState<{ item: Source; lines: string[] }>();
  const [reading, startReading] = useTransition();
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
  const showPreview = (query?: string) => {
    begin();
    const request = query
      ? call('decisions.recall', { session, query })
      : call('decisions.context', { session });
    void request
      .then((result) => {
        setPreview(
          result.ok ? { context: result.data, local: !!query } : { error: result.error.message },
        );
        if (!query) return read();
      })
      .finally(() => setActing(false));
  };
  const toggleSource = (item: Source, path: string, bodyLine: number) => {
    setSource(undefined);
    if (item === source?.item) return;
    startReading(async () => {
      const result = await call('vault.read', { path });
      if (!result.ok) {
        setPreview({ error: result.error.message });
        return;
      }
      const note = result.data;
      const lines = note.preview === 'markdown' ? note.body.split('\n') : [];
      const at = bodyLine - 1;
      if (note.modified !== item.modified || note.supersededBy || !lines[at]) {
        setPreview({
          error: preview?.local
            ? 'The source changed. Run Test recall again.'
            : 'The source changed. Preview context again.',
        });
        return;
      }
      setSource({ item, lines: [lines[at - 1] ?? '', lines[at] ?? '', lines[at + 1] ?? ''] });
    });
  };
  return {
    status,
    error,
    preview,
    acting: acting || reading,
    setOn,
    showPreview,
    source,
    toggleSource,
  };
}
