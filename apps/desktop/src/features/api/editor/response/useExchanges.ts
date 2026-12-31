import type {
  ApiCheck,
  ApiCollection,
  ApiConnection,
  ApiEnvironment,
  ApiOutcome,
  ApiPair,
  ApiRequest,
  ApiResponse,
  ApiUpload,
} from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

type Attempt = {
  id: string;
  scope: string;
  requestId: string;
  environment: string;
  method: string;
  response?: ApiResponse;
  partial?: ApiResponse;
  checked?: ApiCheck[];
  error?: string;
  pinned?: boolean;
  draft: WeakSet<object>;
};
export type LastResult = Pick<ApiResponse, 'status' | 'elapsedMs'> | null;
type Outcome = Pick<Attempt, 'scope' | 'requestId'> & { result: LastResult };
export type Exchanges = ReturnType<typeof useExchanges>;
const limit = 10;

export function useExchanges(
  workspace: string,
  collection?: ApiCollection,
  request?: ApiRequest,
  active?: ApiEnvironment,
) {
  const call = useCall();
  const { machine, live } = usePlace();
  const [history, setHistory] = useState<Attempt[]>([]);
  const [latest, setLatest] = useState<Outcome[]>([]);
  const [selected, select] = useState('');
  const [running, setRunning] = useState<{
    id: string;
    scope: string;
    requestId: string;
    stopping?: boolean;
    cancelFailed?: boolean;
  }>();
  const lock = useRef<string | undefined>(undefined);
  useEffect(
    () => () => {
      if (lock.current) void call('api.cancel', { cancel: lock.current });
    },
    [call],
  );
  const scope = JSON.stringify([machine, workspace, active?.id]);
  const current = request?.id;
  const sending = running?.scope === scope && running.requestId === current;
  const recent = history.filter((row) => row.scope === scope);
  const entries = recent.filter((row) => row.requestId === current);
  const last = entries.find((row) => row.id === selected) ?? entries[0];
  const other = entries.filter((row) => row !== last && row.response);
  const baseline = other.find((row) => row.pinned) ?? other[0];
  const sources: object[] = [];
  if (request) sources.push(request);
  if (collection) sources.push(collection.variables);
  if (collection?.authorization) sources.push(collection.authorization);
  if (active) sources.push(active);
  const stale = last && sources.some((item) => !last.draft.has(item));
  const results = new Map<string, LastResult>();
  for (const row of latest) {
    if (row.scope === scope) results.set(row.requestId, row.result);
  }

  async function send({
    once,
    connection,
    files,
    confirmOrigin,
  }: {
    once?: ApiPair[];
    connection?: ApiConnection;
    files?: ApiUpload[];
    confirmOrigin?: () => void;
  } = {}) {
    if (!request || lock.current || !live || machine !== undefined) return;
    const id = crypto.randomUUID();
    lock.current = id;
    setRunning({ id, scope, requestId: request.id });
    const result = await call('api.send', {
      request,
      attempt: id,
      files,
      variables: [...(collection?.variables ?? []), ...(active?.variables ?? [])],
      authorization: request.auth === 'inherit' ? collection?.authorization : undefined,
      once,
      connection,
      jar: workspace,
    });
    // A weak reference detects later edits without retaining the request or any variable values.
    const row: Attempt = {
      id,
      scope,
      requestId: request.id,
      environment: active?.name ?? 'No environment',
      method: request.method,
      draft: new WeakSet(sources),
    };
    if (result.ok) {
      row.response = result.data;
      row.checked = request.checks;
    } else {
      const details = result.error.details as
        | { reason?: string; partial?: ApiResponse }
        | undefined;
      if (details?.reason === 'confirm_origin' && confirmOrigin) {
        lock.current = undefined;
        setRunning(undefined);
        confirmOrigin();
        return;
      }
      if (details?.reason === 'api_transport' && details.partial?.exchange?.incomplete)
        row.partial = details.partial;
      const lost = result.error.code === 'internal' && details?.reason !== 'api_transport';
      row.error = lost
        ? 'The connection to Mesa ended without a confirmed response.'
        : result.error.message;
      if (lost && !/^(GET|HEAD|OPTIONS|TRACE)$/.test(request.method)) {
        row.error += ' Write outcome unknown. Check the server before sending again.';
      }
    }
    // Only the status and timing outlive history. A pinned response may predate the last send.
    const summary = row.response
      ? { status: row.response.status, elapsedMs: row.response.elapsedMs }
      : null;
    setLatest((old) => [
      ...old.filter((item) => item.scope !== scope || item.requestId !== request.id),
      { scope, requestId: request.id, result: summary },
    ]);
    setHistory((old) => [row, ...old].filter((item, i) => i < limit || item.pinned));
    // Only return this request to its newest attempt. Another selection may have changed mid-send.
    select((chosen) => (entries.some((entry) => entry.id === chosen) ? '' : chosen));
    lock.current = undefined;
    setRunning(undefined);
  }
  // Preserve a send's identity across local check and documentation edits without retaining drafts.
  function trackEdit(next: ApiRequest) {
    if (!request) return;
    const keys = Object.keys({ ...request, ...next }) as (keyof ApiRequest)[];
    if (
      keys.some(
        (key) =>
          !['checks', 'description', 'name', 'examples'].includes(key) &&
          request[key] !== next[key],
      )
    )
      return;
    for (const row of entries) {
      if (row.draft.has(request)) row.draft.add(next);
    }
  }
  function rechecked(response: ApiResponse, checked: ApiCheck[], outcomes: ApiOutcome[]) {
    setHistory((old) =>
      old.map((item) =>
        item.id === last?.id && item.response === response
          ? { ...item, response: { ...response, outcomes }, checked }
          : item,
      ),
    );
  }
  async function cancel() {
    if (!running || running.stopping) return;
    const { id } = running;
    setRunning({ ...running, stopping: true, cancelFailed: false });
    const reply = await call('api.cancel', { cancel: id });
    if (!reply.ok || !reply.data.cancelled)
      setRunning((old) => (old?.id === id ? { ...running, cancelFailed: true } : old));
  }
  // A pinned response belongs to the operation, whose ID changes when its route does.
  function follow(from: string, to: string) {
    const move = <T extends Pick<Attempt, 'requestId' | 'scope'>>(row: T) =>
      row.requestId === from && JSON.parse(row.scope)[1] === workspace
        ? { ...row, requestId: to }
        : row;
    setHistory((old) => old.map(move));
    setLatest((old) => old.map(move));
  }
  function pin(item: Attempt) {
    setHistory((old) =>
      old
        .map((row) =>
          row.scope === item.scope && row.requestId === item.requestId
            ? { ...row, pinned: row.id === item.id && !item.pinned }
            : row,
        )
        .filter((row, i) => i < limit || row.pinned),
    );
  }
  return {
    recent,
    entries,
    canPin: entries.some((row) => row.pinned) || history.filter((row) => row.pinned).length < limit,
    last,
    results,
    baseline,
    stale,
    select,
    trackEdit,
    rechecked,
    pin,
    follow,
    send,
    cancel,
    limit,
    busy: !!running,
    sending,
    stopping: running?.stopping,
    cancelFailed: sending && running.cancelFailed,
    available: machine === undefined && live,
    clear: () => {
      setHistory([]);
      setLatest([]);
      select('');
    },
  };
}
