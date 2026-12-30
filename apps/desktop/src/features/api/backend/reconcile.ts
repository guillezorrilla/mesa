import type { ApiCollection, ApiDraft, ApiPair, ApiRequest } from '@mesa/core/browser';
import type { SessionDraft } from '../sessionDraft';

export type Linked = SessionDraft & { backend: ApiDraft };
/** Without `incoming` the route is gone; with another ID it moved. */
export type Review = { mine: ApiRequest; incoming?: ApiRequest };

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const isBase = (row: ApiPair) => row.key === 'baseUrl';

export function originOf({ project, checkout, session, file, backend }: Linked) {
  return {
    checkout,
    project,
    session,
    file,
    head: backend.head,
    baseUrl: backend.collection.variables.find(isBase)?.value,
    owners: backend.owners,
    accepted: backend.versions,
    baselines: backend.baselines ?? {},
  };
}

/** Follows the checkout's port unless the address was edited or removed here. */
function withServer(current: ApiCollection, server?: ApiPair) {
  if (!server) return current.variables;
  const mine = current.variables.find(isBase);
  if (!mine) return current.origin?.baseUrl ? current.variables : [...current.variables, server];
  if (mine.value !== current.origin?.baseUrl || mine.value === server.value)
    return current.variables;
  return current.variables.map((row) => (row === mine ? { ...mine, value: server.value } : row));
}

/** A route's method and depth, without the server or query. */
function shape(row: ApiRequest, file?: string) {
  const path = row.url.replace(/^(\{\{baseUrl\}\}|https?:\/\/[^/?#]*)/, '').split(/[?#]/)[0] ?? '';
  return JSON.stringify([file, row.method, path.split('/').length]);
}

/** Pairs a missing route with a new one when they are the only two of their shape in a file. */
function moves(missing: [string, ApiRequest][], added: [string, ApiRequest][]) {
  const found = new Map<ApiRequest, ApiRequest>();
  for (const [key, mine] of missing) {
    const next = added.filter(([other]) => other === key);
    if (next[0] && next.length === 1 && missing.filter(([other]) => other === key).length === 1)
      found.set(mine, next[0][1]);
  }
  return found;
}

export function refresh(current: ApiCollection, source: Linked, last?: Linked) {
  const draft = source.backend;
  const baseline = new Map(last?.backend.collection.requests.map((r) => [r.id, r]));
  const next = new Map(draft.collection.requests.map((r) => [r.id, r]));
  const retired = new Set(draft.retired);
  const compared = new Set(draft.compared);
  const owners: ApiDraft['owners'] = current.origin?.owners ?? {};
  const review: Review[] = [];
  const missing: ApiRequest[] = [];
  const origin = originOf(source);
  origin.baseUrl ??= current.origin?.baseUrl;
  origin.owners = { ...owners, ...draft.owners };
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
      const path = owners[id];
      if (origin.accepted[id] !== 'retired' && (retired.has(id) || (path && compared.has(path))))
        missing.push(mine);
      return mine;
    }
    const version = draft.versions[id];
    if (version && origin.accepted[id] === version) {
      remember(id);
      return mine;
    }
    const previous =
      last?.backend.versions[id] === origin.accepted[id] ? baseline.get(id) : undefined;
    const identical = same(mine, incoming);
    if (identical || same(mine, previous)) {
      remember(id);
      return identical ? mine : incoming;
    }
    review.push({ mine, incoming });
    return mine;
  });
  const moved = moves(
    missing.map((row) => [shape(row, owners[row.id]), row]),
    [...next.values()].map((row) => [shape(row, draft.owners[row.id]), row]),
  );
  for (const mine of missing) {
    const incoming = moved.get(mine);
    if (incoming) next.delete(incoming.id);
    review.push({ mine, incoming });
  }
  for (const id of next.keys()) remember(id);
  const variables = withServer(current, draft.collection.variables.find(isBase));
  const changed =
    next.size ||
    variables !== current.variables ||
    requests.some((r, index) => r !== current.requests[index]) ||
    !same(origin, current.origin);
  return {
    review,
    collection: changed
      ? { ...current, origin, variables, requests: [...requests, ...next.values()] }
      : current,
  };
}
