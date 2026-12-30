import type { ApiCollection, ApiDraft, ApiRequest } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { copyDraft, type SessionDraft } from './sessionDraft';
import type { Studio } from './useStudio';

type Linked = SessionDraft & { backend: ApiDraft };
type Review = { mine: ApiRequest; incoming?: ApiRequest };
type Sync = {
  source: Linked;
  review: Review[];
  undo?: { before: ApiCollection; after: ApiCollection; review: Review[]; retired?: boolean };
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
    baselines: backend.baselines ?? {},
  };
}

function refresh(current: ApiCollection, source: Linked, last?: Sync) {
  const draft = source.backend;
  const baseline = new Map(last?.source.backend.collection.requests.map((r) => [r.id, r]));
  const next = new Map(draft.collection.requests.map((r) => [r.id, r]));
  const retired = new Set(draft.retired);
  const compared = new Set(draft.compared);
  const review: Review[] = [];
  const origin = originOf(source);
  origin.owners = { ...current.origin?.owners, ...draft.owners };
  origin.accepted = { ...current.origin?.accepted };
  origin.baselines = { ...current.origin?.baselines };
  const remember = (id: string) => {
    const version = draft.versions[id];
    const print = draft.baselines?.[id];
    if (version) origin.accepted[id] = version;
    if (print) origin.baselines[id] = print;
  };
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
    if (version && origin.accepted[id] === version) {
      remember(id);
      return mine;
    }
    const previous =
      last?.source.backend.versions[id] === origin.accepted[id] ? baseline.get(id) : undefined;
    const identical = same(mine, incoming);
    if (identical || same(mine, previous)) {
      remember(id);
      return identical ? mine : incoming;
    }
    review.push({ mine, incoming });
    return mine;
  });
  for (const id of next.keys()) remember(id);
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
  const [adoption, adopt] = useState(s.adoption);
  if (adoption !== s.adoption) {
    adopt(s.adoption);
    setSync({});
  }
  const { collection } = s;
  const run = useRun();
  const { act } = useAct();
  // An acceptance can finish after edits, a new checkout review or a library reload.
  const latest = useRef<{ workspace: Studio['workspace']; sync: typeof sync } | undefined>(
    undefined,
  );
  useLayoutEffect(() => {
    latest.current = { workspace: s.workspace, sync };
    return () => {
      latest.current = undefined;
    };
  }, [s.workspace, sync]);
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
  const resolve = (item: Review, accept: boolean) =>
    act(async () => {
      if (!active) return undefined;
      const rest = review.filter((r) => r !== item);
      const id = item.mine.id;
      const owners = { ...source.owners };
      const accepted = { ...source.accepted };
      const baselines = { ...source.baselines };
      const version = active.source.backend.versions[id];
      const retired = accept && !item.incoming;
      let requests = collection.requests;
      if (accept && item.incoming) {
        const mine = requests.find((r) => r.id === id);
        if (!mine) return undefined;
        const merged = await run('api.resolveDraft', {
          project: source.project,
          checkout: source.checkout,
          mine,
          incoming: item.incoming,
          baseline: baselines[id],
          accepted: accepted[id],
        });
        if (!merged || latest.current?.workspace !== s.workspace || latest.current.sync !== sync)
          return undefined;
        requests = requests.map((row) => (row.id === id ? merged : row));
      }
      if (retired) {
        requests = requests.filter((row) => row.id !== id);
        delete owners[id];
        delete accepted[id];
        delete baselines[id];
        active.source.rememberOwners?.(owners);
      } else if (version || !item.incoming) {
        accepted[id] = version ?? 'retired';
        const print = active.source.backend.baselines?.[id];
        if (print) baselines[id] = print;
      }
      const after = { ...collection, requests, origin: { ...source, owners, accepted, baselines } };
      s.edit(after);
      record({ ...active, review: rest, undo: { before: collection, after, review, retired } });
      return undefined;
    });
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
            if (undo.retired) active.source.rememberOwners?.(undo.before.origin?.owners ?? {});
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
