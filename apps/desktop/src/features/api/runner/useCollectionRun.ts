import type {
  ApiCollection,
  ApiEnvironment,
  ApiRequest,
  ApiRun,
  ApiRunReport,
} from '@mesa/core/browser';
import { useEffect, useRef, useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { requestFolders } from '../requestFolders';
import { useDataset } from './useDataset';
import { useLoad } from './useLoad';
import { useRunAccess } from './useRunAccess';

export type RunTab = 'requests' | 'data' | 'access' | 'load' | 'results';

export function useCollectionRun(collection: ApiCollection, environment?: ApiEnvironment) {
  const call = useCall();
  const [folder, setFolder] = useState('');
  const [order, setOrder] = useState(collection.requests);
  const [captures, setCaptures] = useState<Record<string, string>>({});
  const [excluded, setExcluded] = useState<string[]>([]);
  const [tab, setTab] = useState<RunTab>('requests');
  const [timeout, setTimeoutMs] = useState('300000');
  const [bail, setBail] = useState(false);
  const [error, setError] = useState('');
  const data = useDataset(setError);
  const load = useLoad();
  // What the last finished run used: only typing since then is lost on leaving.
  const [ran, setRan] = useState({ text: '', captures, timeout });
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

  const scoped = order.filter(
    (r) => !folder || r.folder === folder || r.folder.startsWith(`${folder}/`),
  );
  const selected = scoped.filter((r) => !excluded.includes(r.id));
  const access = useRunAccess(
    collection,
    [...collection.variables, ...(environment?.variables ?? [])],
    selected,
  );
  const blocked = selected.find((r) => r.client || r.requiresScript || r.runnerHooks?.blocked);

  const canRun = !running && !blocked && selected.length > 0 && data.status === 'ready';

  function move(index: number, by: number) {
    const source = scoped[index];
    const target = scoped[index + by];
    if (!source || !target) return;
    setOrder(order.map((r) => (r === source ? target : r === target ? source : r)));
  }

  function pick(requests: ApiRequest[], on: boolean) {
    const ids = requests.map((r) => r.id);
    const others = excluded.filter((id) => !ids.includes(id));
    setExcluded(on ? others : [...others, ...ids]);
  }

  // With a report, only the steps that failed in it run again.
  function run(again?: ApiRunReport) {
    if (active.current || !canRun) return;
    const timeoutMs = Number(timeout);
    // The form checks this field only while its tab is open.
    if (!Number.isInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 300000) {
      setTab('requests');
      return setError('Use a run timeout of 1 to 300000 ms.');
    }
    if (access.unknown) {
      setTab('access');
      return setError('A variable named in Private values has no value.');
    }
    const requests = collection.requests.filter((r) => selected.includes(r));
    const retry = again?.steps.flatMap((step) => {
      const request = collection.requests[step.requestIndex];
      const requestIndex = request ? requests.indexOf(request) : -1;
      return step.passed || requestIndex < 0 ? [] : [{ row: step.row, requestIndex }];
    });
    if (retry && !retry.length) return setError('Select a request that failed to run it again.');
    const runId = crypto.randomUUID();
    active.current = runId;
    setStopping(false);
    setError('');
    const plan: ApiRun = {
      runId,
      // Saved examples are never sent, and can be larger than a run may be.
      collection: { ...collection, requests: requests.map((r) => ({ ...r, examples: undefined })) },
      folder,
      bail,
      timeoutMs,
      variables: environment?.variables ?? [],
      order: selected.map((r) => r.id),
      retry,
      load: again ? undefined : load.plan,
      captures: Object.fromEntries(
        selected.flatMap(({ id }) => {
          const pointer = Object.hasOwn(captures, id) && captures[id];
          return pointer ? [[id, pointer]] : [];
        }),
      ),
      dataset: data.text.trim() ? { format: data.format, text: data.text } : undefined,
      ...access.plan,
    };
    start(async () => {
      const result = await call('api.run', plan);
      active.current = undefined;
      if (!result.ok) {
        // Rust names an item by its place in the plan.
        return setError(
          result.error.message.replace(/\/collection\/requests\/(\d+)/, (path, index) => {
            const request = requests[Number(index)];
            return request
              ? [collection.name, request.folder, request.name].filter(Boolean).join('/')
              : path;
          }),
        );
      }
      // The report counts within the plan; show and copy it by the whole collection.
      const steps = result.data.steps.map((step) => {
        const request = requests[step.requestIndex];
        return request ? { ...step, requestIndex: collection.requests.indexOf(request) } : step;
      });
      const measured = result.data.load && {
        ...result.data.load,
        byRequest: result.data.load.byRequest.map((r) => {
          const request = requests[r.requestIndex];
          return request ? { ...r, requestIndex: collection.requests.indexOf(request) } : r;
        }),
      };
      setReport({ ...result.data, steps, load: measured });
      setRan({ text: data.text, captures, timeout });
      setTab('results');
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
    scoped,
    selected,
    pick,
    blocked,
    canRun,
    move,
    captures,
    setCaptures,
    data,
    access,
    load,
    dirty:
      access.typed ||
      data.text !== ran.text ||
      captures !== ran.captures ||
      timeout !== ran.timeout,
    tab,
    setTab,
    timeout,
    setTimeoutMs,
    bail,
    setBail,
    report,
    error,
    running,
    stopping,
    run,
    cancel,
  };
}

export type CollectionRun = ReturnType<typeof useCollectionRun>;
