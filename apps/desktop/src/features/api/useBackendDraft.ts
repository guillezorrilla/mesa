import type { ApiCollection, ApiDraft, ApiRequest } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { copyDraft, type SessionDraft } from './sessionDraft';
import type { Studio } from './useStudio';

type Linked = SessionDraft & { backend: ApiDraft };
type Review = { mine: ApiRequest; incoming?: ApiRequest };
type Sync = {
  source: Linked;
  review: Review[];
  undo?: { before: ApiCollection; after: ApiCollection; review: Review[] };
};

const same = (a?: ApiRequest, b?: ApiRequest) => JSON.stringify(a) === JSON.stringify(b);

function originOf({ project, checkout, session, file, backend }: Linked) {
  return { checkout, project, session, file, head: backend.head, owners: backend.owners };
}

// After a restart there is no baseline, so every difference goes to review.
function refresh(current: ApiCollection, source: Linked, last?: Sync) {
  const draft = source.backend;
  const baseline = new Map(last?.source.backend.collection.requests.map((r) => [r.id, r]));
  const next = new Map(draft.collection.requests.map((r) => [r.id, r]));
  const retired = new Set(draft.retired);
  const review: Review[] = [];
  const origin = originOf(source);
  origin.owners = { ...current.origin?.owners, ...draft.owners };
  const requests = current.requests.map((mine) => {
    const incoming = next.get(mine.id);
    next.delete(mine.id);
    const previous = baseline.get(mine.id);
    if (!incoming) {
      const path = current.origin?.owners[mine.id];
      if (retired.has(mine.id) || (path && draft.compared.includes(path))) review.push({ mine });
      return mine;
    }
    if (same(mine, incoming)) return mine;
    if (same(mine, previous)) return incoming;
    if (!same(previous, incoming) || last?.review.some((r) => r.mine.id === mine.id)) {
      review.push({ mine, incoming });
    }
    return mine;
  });
  const changed =
    next.size ||
    requests.some((r, index) => r !== current.requests[index]) ||
    JSON.stringify(origin) !== JSON.stringify(current.origin);
  return {
    review,
    collection: changed
      ? { ...current, origin, requests: [...requests, ...next.values()] }
      : current,
  };
}

export function useBackendDraft(s: Studio, draft?: SessionDraft, clear?: () => void) {
  const [sync, setSync] = useState<Record<string, Sync | undefined>>({});
  const { collection } = s;
  const active = collection && Object.hasOwn(sync, collection.id) ? sync[collection.id] : undefined;
  const receive = useEffectEvent((source: Linked, workspace: string) => {
    const { collection: incoming } = source.backend;
    const owner = s.workspaces.find((w) => w.collections.some((c) => c.id === incoming.id));
    if (owner && owner.id !== workspace) {
      s.switchWorkspace(owner.id);
      if (owner.archived) clear?.();
      return;
    }
    const current = owner?.collections.find((c) => c.id === incoming.id);
    const state: Sync = { source, review: [] };
    if (current) {
      if (current.origin) {
        const result = refresh(current, source, sync[current.id]);
        state.review = result.review;
        if (result.collection !== current) {
          state.undo = { before: current, after: result.collection, review: result.review };
        }
      }
      s.receive(state.undo?.after ?? current);
    } else if (incoming.requests.length) {
      s.receive({ ...incoming, origin: originOf(source) });
    } else {
      clear?.();
      return;
    }
    setSync({ ...sync, [incoming.id]: state });
    clear?.();
  });
  const ready = !s.pending && !s.busy;
  const workspace = s.workspace.id;
  useEffect(() => {
    if (draft?.backend && ready) receive({ ...draft, backend: draft.backend }, workspace);
  }, [draft, ready, workspace]);

  if (!collection) return;
  const source = collection.origin ?? (active && originOf(active.source));
  if (!source) return;
  const review = active?.review ?? [];
  const undo = active?.undo;
  const record = (state?: Sync) => setSync({ ...sync, [collection.id]: state });
  const resolve = (item: Review, accept: boolean) => {
    if (!active) return;
    const rest = review.filter((r) => r !== item);
    if (!accept) return record({ ...active, review: rest });
    const requests = collection.requests.flatMap((row) =>
      row.id !== item.mine.id ? [row] : item.incoming ? [item.incoming] : [],
    );
    const after = { ...collection, requests };
    s.edit(after);
    record({ ...active, review: rest, undo: { before: collection, after, review } });
  };
  return {
    source,
    file: (s.request && source.owners[s.request.id]) || source.file,
    warnings: active?.source.backend.warnings ?? [],
    review,
    resolve,
    detached: !collection.origin,
    toggleLink: () => {
      if (collection.origin) {
        const detached = { ...collection };
        delete detached.origin;
        s.edit(detached);
        record();
      } else if (active) {
        const result = refresh(collection, active.source);
        s.edit(result.collection);
        record({ ...active, review: result.review });
      }
    },
    undo:
      active && undo?.after === collection
        ? () => {
            s.edit(undo.before);
            record({ source: active.source, review: undo.review });
          }
        : undefined,
    fork: active?.source.backend.collection.requests.length
      ? () => {
          const { data, project, checkout, file, session } = copyDraft(active.source);
          const copy = data.collections[0];
          if (copy) s.receive({ ...copy, source: { project, checkout, file, session } });
        }
      : undefined,
  };
}
