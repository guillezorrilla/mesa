import type { ApiCollection, ApiWorkspace } from '@mesa/core/browser';
import { validView } from '../import/migration';

const same = (a: readonly unknown[], b: readonly unknown[]) =>
  a.length === b.length && a.every((item, i) => item === b[i]);

/** Whether a collection's own fields, apart from its requests, are the same objects. */
const alike = (a: ApiCollection, b: ApiCollection) =>
  Object.entries(a).every(
    ([key, value]) => key === 'requests' || b[key as keyof ApiCollection] === value,
  );

/** `list` with `item` in place, a new one after the neighbour it has in `order`. */
function place<T extends { id: string }>(list: T[], item: T, order: T[]) {
  if (list.some((old) => old.id === item.id))
    return list.map((old) => (old.id === item.id ? item : old));
  const before = new Set(order.slice(0, order.indexOf(item)).map(({ id }) => id));
  const at = Math.max(-1, ...list.flatMap(({ id }, i) => (before.has(id) ? [i] : []))) + 1;
  return [...list.slice(0, at), item, ...list.slice(at)];
}

/**
 * The saved workspaces with one request, environment or collection of `now` brought up to date.
 * Every other draft stays out. A collection brings its own fields, not its requests.
 */
export function withItem(saved: ApiWorkspace[], now: ApiWorkspace, id: string): ApiWorkspace[] {
  const old = saved.find((w) => w.id === now.id);
  const base = old ?? { ...now, collections: [], environments: [] };
  let { collections, environments } = base;
  const environment = now.environments.find((e) => e.id === id);
  const owner = now.collections.find((c) => c.id === id || c.requests.some((r) => r.id === id));
  if (environment && environments.includes(environment)) return saved;
  if (environment) environments = place(environments, environment, now.environments);
  else if (owner) {
    const kept = collections.find((c) => c.id === owner.id);
    const request = owner.requests.find((r) => r.id === id);
    const before = kept?.requests ?? [];
    const unchanged = request ? before.includes(request) : kept && alike(owner, kept);
    if (unchanged) return saved;
    const next = {
      ...(request && kept ? kept : owner),
      requests: request ? place(before, request, owner.requests) : before,
    };
    // The draft's own objects tell that nothing else in it is waiting.
    const whole = same(next.requests, owner.requests) && alike(owner, next);
    const others = collections.map((c) =>
      request && c.id !== owner.id && c.requests.some((r) => r.id === id)
        ? { ...c, requests: c.requests.filter((r) => r.id !== id) }
        : c,
    );
    collections = place(others, whole ? owner : next, now.collections);
  } else return saved;
  if (same(collections, now.collections)) collections = now.collections;
  if (same(environments, now.environments)) environments = now.environments;
  const next = { ...base, collections, environments };
  next.view = validView(next, now.view);
  return old ? saved.map((w) => (w === old ? next : w)) : [...saved, next];
}
