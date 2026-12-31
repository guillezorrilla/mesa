import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Credentials } from './schemes';

/** Credentials typed in the Authorization tab, for the one origin they were typed for. */
export type TypedAuth = {
  origin: string;
  /** When it was last typed, so another origin can start from the newest. */
  at: number;
  credentials?: Credentials;
  /** By variable name: a token or key whose header is saved as `{{name}}`. */
  values: Record<string, string>;
  /** How to get a new OAuth 2 token. */
  grant?: Record<string, string>;
};

/** By the ID of a request or collection, then by sign-in and origin. */
type Held = Record<string, Record<string, TypedAuth>>;
type Changes = Record<string, Record<string, TypedAuth | null>>;

/** Long enough that typing a value saves it once. */
const SETTLE_MS = 600;

/**
 * What was typed in the Authorization tabs of a workspace. Mesa keeps it encrypted, apart from the
 * library, so it is in no export, share or agent's answer. Without a workspace it stays in memory.
 */
export function useTypedStore(workspace = '') {
  const call = useCall();
  const [all, setAll] = useState<Record<string, Held>>({});
  const [error, setError] = useState('');
  const latest = useRef(all);
  const unsaved = useRef<Record<string, Changes>>({});
  const timer = useRef<number>(undefined);
  const saving = useRef(Promise.resolve());
  const loaded = useRef(new Set<string>());

  function hold(of: string, held: Held) {
    latest.current = { ...latest.current, [of]: held };
    setAll(latest.current);
  }
  async function save() {
    const changes = unsaved.current;
    unsaved.current = {};
    let problem = '';
    for (const [of, set] of Object.entries(changes)) {
      const reply = await call('api.secrets', { workspace: of, set });
      if (reply.ok) continue;
      problem = `Not saved. ${reply.error.message}`;
      // The next save tries again, with what was typed since on top.
      const newer = unsaved.current[of] ?? {};
      const items = Object.keys({ ...set, ...newer });
      unsaved.current[of] = Object.fromEntries(
        items.map((item) => [item, { ...set[item], ...newer[item] }]),
      );
    }
    setError(problem);
  }
  // One after another, so an older value never lands on a newer one.
  function flush() {
    window.clearTimeout(timer.current);
    saving.current = saving.current.then(save);
  }
  function put(item: string, key: string, entry: TypedAuth | null) {
    const { [key]: _, ...rest } = latest.current[workspace]?.[item] ?? {};
    const next = entry ? { ...rest, [key]: entry } : rest;
    hold(workspace, { ...latest.current[workspace], [item]: next });
    if (!workspace) return;
    const mine = unsaved.current[workspace] ?? {};
    unsaved.current[workspace] = { ...mine, [item]: { ...mine[item], [key]: entry } };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, SETTLE_MS);
  }

  useEffect(() => {
    if (!workspace || loaded.current.has(workspace)) return;
    let gone = false;
    void call('api.secrets', { workspace }).then((reply) => {
      if (gone) return;
      if (!reply.ok) return setError(reply.error.message);
      loaded.current.add(workspace);
      // What was typed while this was read is newer.
      const mine = latest.current[workspace] ?? {};
      const kept = reply.data.auth as Held;
      const items = Object.keys({ ...kept, ...mine });
      const held = items.map((item) => [item, { ...kept[item], ...mine[item] }]);
      latest.current = { ...latest.current, [workspace]: Object.fromEntries(held) };
      setAll(latest.current);
    });
    return () => {
      gone = true;
    };
  }, [call, workspace]);
  const leave = useEffectEvent(flush);
  useEffect(() => () => leave(), []);

  return {
    error,
    of: (item: string) => all[workspace]?.[item] ?? {},
    put,
    /** Changes what is held now, for an answer that comes later than the render it was asked in. */
    change: (item: string, key: string, next: (now?: TypedAuth) => TypedAuth) =>
      put(item, key, next(latest.current[workspace]?.[item]?.[key])),
    /** Copies it to a request's new ID. Saving the library forgets what the old one held. */
    follow: (from: string, to: string) => {
      const entries = Object.entries(latest.current[workspace]?.[from] ?? {});
      for (const [key, entry] of entries) put(to, key, entry);
    },
  };
}
export type TypedStore = ReturnType<typeof useTypedStore>;
