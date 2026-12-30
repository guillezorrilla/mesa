import type { ApiCollection } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { copyDraft, type SessionDraft } from '../sessionDraft';
import type { Studio } from '../useStudio';
import { type Linked, originOf, type Review, refresh } from './reconcile';

type Moved = { from: string; to: string };
type Sync = {
  source: Linked;
  review: Review[];
  undo?: {
    before: ApiCollection;
    after: ApiCollection;
    review: Review[];
    /** An operation left the checkout's inventory. */
    forgot?: boolean;
    moved?: Moved;
  };
};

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
        const result = refresh(current, source, sync[current.id]?.source);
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
      const { mine, incoming } = item;
      const { versions, baselines: prints } = active.source.backend;
      const owners = { ...source.owners };
      const accepted = { ...source.accepted };
      const baselines = { ...source.baselines };
      const moved = incoming && incoming.id !== mine.id;
      const remember = (id: string) => {
        const version = versions[id];
        const print = prints?.[id];
        if (version) accepted[id] = version;
        if (print) baselines[id] = print;
      };
      let requests = collection.requests;
      if (accept && incoming) {
        const edited = requests.find((r) => r.id === mine.id);
        if (!edited) return undefined;
        const merged = await run('api.resolveDraft', {
          project: source.project,
          checkout: source.checkout,
          mine: { ...edited, id: incoming.id },
          incoming,
          baseline: baselines[mine.id],
          accepted: accepted[mine.id],
        });
        if (!merged || latest.current?.workspace !== s.workspace || latest.current.sync !== sync)
          return undefined;
        requests = requests.map((row) => (row === edited ? merged : row));
      }
      const forgot = accept && (moved || !incoming);
      if (forgot) {
        requests = requests.filter((row) => row.id !== mine.id);
        delete owners[mine.id];
        delete accepted[mine.id];
        delete baselines[mine.id];
        active.source.rememberOwners?.(owners);
      } else if (moved || !incoming) {
        // The old route stays as a request of its own, beside the one that replaced it.
        accepted[mine.id] = 'retired';
        if (incoming) requests = [...requests, incoming];
      }
      if (incoming) remember(incoming.id);
      const after = { ...collection, requests, origin: { ...source, owners, accepted, baselines } };
      const move = accept && moved ? { from: mine.id, to: incoming.id } : undefined;
      s.edit(after, move);
      const rest = review.filter((r) => r !== item);
      record({
        ...active,
        review: rest,
        undo: { before: collection, after, review, forgot, moved: move },
      });
      return undefined;
    });
  return {
    source,
    file: (s.request && source.owners[s.request.id]) || source.file,
    warnings: active?.source.backend.warnings ?? [],
    note: active?.source.backend.collection.requests.find((r) => r.id === s.request?.id)
      ?.description,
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
            if (undo.forgot) active.source.rememberOwners?.(undo.before.origin?.owners ?? {});
            const { moved } = undo;
            s.edit(undo.before, moved && { from: moved.to, to: moved.from });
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
