import type { ApiCollection, ApiDraft, ApiRequest } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { copyDraft, type SessionDraft } from './sessionDraft';
import type { Studio } from './useStudio';

type Linked = SessionDraft & { backend: ApiDraft };
type Review = { mine: ApiRequest; incoming?: ApiRequest; previous?: ApiRequest };
type Sync = {
  source: Linked;
  review: Review[];
  undo?: { before: ApiCollection; after: ApiCollection; review: Review[] };
};

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function originOf({ project, checkout, session, file, backend }: Linked) {
  return {
    checkout,
    project,
    session,
    file,
    head: backend.head,
    owners: backend.owners,
    accepted: backend.versions,
  };
}

// Only take upstream changes. Local examples and tests survive even an explicit acceptance.
function update(row: ApiRequest, incoming: ApiRequest, previous?: ApiRequest) {
  const result = { ...incoming, settings: row.settings };
  // Serialized content and editor rows must move together, including disabled inputs.
  const edited = (key: keyof ApiRequest) => !previous || !same(row[key], previous[key]);
  if (edited('body') || edited('bodyDraft')) {
    result.body = row.body;
    result.bodyDraft = row.bodyDraft;
  }
  if (previous ? edited('params') || previous.url === incoming.url : row.params?.length) {
    result.params = row.params;
    result.url = row.url;
  }
  if (edited('checks')) result.checks = row.checks;
  if (edited('headers') || edited('auth')) {
    result.headers = row.headers;
    if (incoming.auth !== 'blocked') result.auth = row.auth;
  }
  for (const key of ['name', 'folder', 'description', 'method'] as const) {
    if (previous && previous[key] === incoming[key]) result[key] = row[key];
  }
  return result;
}

function refresh(current: ApiCollection, source: Linked, last?: Sync) {
  const draft = source.backend;
  const baseline = new Map(last?.source.backend.collection.requests.map((r) => [r.id, r]));
  const pending = new Map(last?.review.map((r) => [r.mine.id, r]));
  const next = new Map(draft.collection.requests.map((r) => [r.id, r]));
  const retired = new Set(draft.retired);
  const compared = new Set(draft.compared);
  const review: Review[] = [];
  const origin = originOf(source);
  origin.owners = { ...current.origin?.owners, ...draft.owners };
  origin.accepted = { ...current.origin?.accepted };
  const requests = current.requests.map((mine) => {
    const { id } = mine;
    const incoming = next.get(id);
    next.delete(id);
    if (!incoming) {
      const path = current.origin?.owners[id];
      if (origin.accepted[id] !== 'retired' && (retired.has(id) || (path && compared.has(path)))) {
        review.push({ mine });
      }
      return mine;
    }
    const version = draft.versions[id];
    if (version && origin.accepted[id] === version) return mine;
    const previous = pending.has(id) ? pending.get(id)?.previous : baseline.get(id);
    const identical = same(mine, incoming);
    if (identical || same(mine, previous)) {
      if (version) origin.accepted[id] = version;
      return identical ? mine : incoming;
    }
    review.push({ mine, incoming, previous });
    return mine;
  });
  for (const id of next.keys()) {
    const version = draft.versions[id];
    if (version) origin.accepted[id] = version;
  }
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
    const id = item.mine.id;
    const owners = { ...source.owners };
    const accepted = { ...source.accepted };
    const version = active.source.backend.versions[id];
    if (accept && !item.incoming) {
      delete owners[id];
      delete accepted[id];
    } else if (version || !item.incoming) {
      accepted[id] = version ?? 'retired';
    }
    const requests = collection.requests.flatMap((row) => {
      if (!accept || row.id !== id) return [row];
      return item.incoming ? [update(row, item.incoming, item.previous)] : [];
    });
    const after = { ...collection, requests, origin: { ...source, owners, accepted } };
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
