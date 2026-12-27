import type { MergePreview } from '@mesa/core';
import { useState, useTransition } from 'react';
import { useCall, useCommandWhen, useRun } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/** Only a click builds a checkout. Later reads compare the selection to the examined heads. */
export function useMergePreview(parent: string, project: string, ids: string[]) {
  const [excluded, setExcluded] = useState<string[]>([]);
  const workers = ids.filter((id) => !excluded.includes(id));
  const selection = { parent, project, workers };
  const read = useCommandWhen(workers.length > 0, 'sessions.preview', selection);
  const call = useCall();
  const run = useRun();
  const [result, setResult] = useState<MergePreview>();
  const [error, setError] = useState<string>();
  const [active, setActive] = useState<string>();
  const [busy, start] = useTransition();
  const stale =
    result &&
    (result.stale || read.error || read.data?.stale || result.revisions !== read.data?.revisions);
  useEvery(read.refresh, result && !stale && !busy && !read.busy ? 5000 : undefined);
  function toggle(id: string) {
    setResult(undefined);
    setError(undefined);
    setExcluded(
      excluded.includes(id) ? excluded.filter((other) => other !== id) : [...excluded, id],
    );
  }
  function preview(check: boolean) {
    const expect = read.data?.revisions;
    if (!expect) return;
    const id = crypto.randomUUID();
    setActive(id);
    setResult(undefined);
    setError(undefined);
    start(async () => {
      const reply = await call('sessions.preview', { ...selection, run: { id, expect, check } });
      setActive(undefined);
      await read.refresh();
      if (reply.ok) setResult(reply.data);
      else setError(reply.error.message);
    });
  }
  return {
    read,
    workers,
    toggle,
    result,
    stale,
    error,
    busy,
    preview,
    cancel: active
      ? () => void run('sessions.cancelPreview', { parent, project, id: active })
      : undefined,
  };
}
