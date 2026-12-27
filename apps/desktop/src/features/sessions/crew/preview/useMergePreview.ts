import type { MergePreview } from '@mesa/core';
import { useEffect, useRef, useState, useTransition } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall, useCommandWhen, useRun } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/** Only a click builds a checkout. Later reads compare the selection to the examined heads. */
export function useMergePreview(parent: string, project: string, ids: string[]) {
  const [selected, setSelected] = useState(ids);
  const workers = ids.filter((id) => selected.includes(id));
  const selection = { parent, project, workers };
  const read = useCommandWhen(workers.length > 0, 'sessions.preview', selection);
  const call = useCall();
  const run = useRun();
  const [result, setResult] = useState<MergePreview>();
  const [error, setError] = useState<string>();
  const toast = useToast();
  const pending = useRef<AbortController | undefined>(undefined);
  useEffect(() => () => pending.current?.abort(), []);
  const [active, setActive] = useState(false);
  const [busy, start] = useTransition();
  const stale =
    result &&
    (result.stale || read.error || read.data?.stale || result.revisions !== read.data?.revisions);
  useEvery(read.refresh, workers.length && !stale && !busy && !read.busy ? 5000 : undefined);
  function toggle(id: string) {
    setResult(undefined);
    setError(undefined);
    setSelected(
      selected.includes(id) ? selected.filter((other) => other !== id) : [...selected, id],
    );
  }
  function preview(check: boolean) {
    const expect = read.data?.revisions;
    if (!expect) return;
    const id = crypto.randomUUID();
    const controller = new AbortController();
    pending.current = controller;
    controller.signal.addEventListener(
      'abort',
      () => void run('sessions.cancelPreview', { parent, project, id }),
    );
    setActive(true);
    setResult(undefined);
    setError(undefined);
    start(async () => {
      const reply = await call('sessions.preview', { ...selection, run: { id, expect, check } });
      pending.current = undefined;
      setActive(false);
      if (controller.signal.aborted && !reply.ok && reply.error.code === 'internal')
        toast(reply.error.message);
      if (!controller.signal.aborted) await read.refresh();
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
    cancel: active ? () => pending.current?.abort() : undefined,
  };
}
