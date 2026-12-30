import type { ApiCollection, ApiEnvironment, ApiRun, ApiRunReport } from '@mesa/core/browser';
import { useEffect, useRef, useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { requestFolders } from '../requestFolders';

export function useCollectionRun(collection: ApiCollection, environment?: ApiEnvironment) {
  const call = useCall();
  const [folder, setFolder] = useState('');
  const [order, setOrder] = useState(collection.requests);
  const [captures, setCaptures] = useState<Record<string, string>>({});
  const [text, setText] = useState('');
  const [format, setFormat] = useState<'csv' | 'json'>('csv');
  const [timeout, setTimeoutMs] = useState('300000');
  const [bail, setBail] = useState(false);
  const [error, setError] = useState('');
  const [report, setReport] = useState<ApiRunReport>();
  const [running, start] = useTransition();
  const [stopping, setStopping] = useState(false);
  const active = useRef<string | undefined>(undefined);

  useEffect(
    () => () => {
      if (active.current) void call('api.cancelRun', { runId: active.current });
    },
    [call],
  );

  const selected = order.filter(
    (r) => !folder || r.folder === folder || r.folder.startsWith(`${folder}/`),
  );
  const blocked = selected.find((r) => r.client || r.requiresScript || r.runnerHooks?.blocked);

  function move(index: number, by: number) {
    const source = selected[index];
    const target = selected[index + by];
    if (!source || !target) return;
    setOrder(order.map((r) => (r === source ? target : r === target ? source : r)));
  }

  function run() {
    if (active.current || blocked || !selected.length) return;
    const runId = crypto.randomUUID();
    active.current = runId;
    setStopping(false);
    setError('');
    const plan: ApiRun = {
      runId,
      collection,
      folder,
      bail,
      timeoutMs: Number(timeout),
      variables: environment?.variables ?? [],
      order: selected.map((r) => r.id),
      captures: Object.fromEntries(
        selected.flatMap(({ id }) => {
          const pointer = Object.hasOwn(captures, id) && captures[id];
          return pointer ? [[id, pointer]] : [];
        }),
      ),
      dataset: text.trim() ? { format, text } : undefined,
    };
    start(async () => {
      const result = await call('api.run', plan);
      active.current = undefined;
      if (result.ok) setReport(result.data);
      else setError(result.error.message);
    });
  }

  async function cancel() {
    const runId = active.current;
    if (!runId || stopping) return;
    setError('');
    setStopping(true);
    const result = await call('api.cancelRun', { runId });
    if (active.current === runId && (!result.ok || !result.data.cancelled)) {
      setStopping(false);
      setError(result.ok ? 'Could not find the active run.' : result.error.message);
    }
  }

  return {
    folders: requestFolders(collection.requests),
    folder,
    setFolder,
    selected,
    blocked,
    move,
    captures,
    setCaptures,
    text,
    setText,
    format,
    setFormat,
    timeout,
    setTimeoutMs,
    bail,
    setBail,
    report,
    back: () => setReport(undefined),
    error,
    running,
    stopping,
    run,
    cancel,
  };
}
