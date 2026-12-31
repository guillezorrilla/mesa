import type { ApiAuthScheme, ApiPair, ApiRequest } from '@mesa/core/browser';
import { effectiveVariables, needsValue, referenceIn } from '../variables/scope';
import { destinationFor } from './destination';
import { fillAll, fillText } from './fillText';
import { type Credentials, initialCredentials, readyCredentials, schemeFields } from './schemes';
import type { TypedAuth, TypedStore } from './useTypedStore';

const grantSecrets = ['clientSecret', 'password'];

/**
 * What another origin may start from: options, and the variables named in place of secrets. A secret
 * itself never leaves the origin it was typed for.
 */
function carried(from: TypedAuth, scheme?: ApiAuthScheme) {
  const open = new Set([
    'query',
    ...(scheme ? schemeFields[scheme].flatMap(({ key, kind }) => (kind ? [key] : [])) : []),
  ]);
  let left = false;
  const pick = <T>(all: Record<string, T> = {}, safe: (key: string) => boolean) =>
    Object.fromEntries(
      Object.entries(all).filter(([key, value]) => {
        const kept = safe(key) || (typeof value === 'string' && !!referenceIn(value));
        if (!kept && value) left = true;
        return kept;
      }),
    );
  const next = {
    credentials: from.credentials && {
      ...initialCredentials(scheme),
      ...pick(from.credentials, (key) => open.has(key)),
    },
    values: pick(from.values, () => false),
    grant: from.grant && pick(from.grant, (key) => !grantSecrets.includes(key)),
  };
  return { ...next, moved: left ? from.origin : undefined };
}

/** What `owner` holds for this request's sign-in, and what a send can take from it. */
export function useTypedAuth(
  store: TypedStore,
  /** The ID of the request or collection that holds it, then the rule's own place there. */
  [item = '', ...place]: string[],
  request: ApiRequest,
  variables: ApiPair[],
  { scheme, secrets }: { scheme?: ApiAuthScheme; secrets: string[] },
) {
  const sign = JSON.stringify([...place, scheme ?? '']);
  const keyOf = (origin: string) => JSON.stringify([sign, origin]);
  const destination = destinationFor(request, variables);
  const entries = store.of(item);
  // What was typed before the URL was known goes to the first origin the request has.
  const held = entries[keyOf(destination)] ?? entries[keyOf('')];
  const last = Object.entries(entries)
    .filter(([key, entry]) => key === keyOf(entry.origin))
    .sort(([, a], [, b]) => b.at - a.at)[0]?.[1];
  const { moved, ...start } = held || !last ? { moved: undefined, ...held } : carried(last, scheme);
  const known = effectiveVariables(variables);
  // A header naming a variable that has a value shows that variable. The first send still asks.
  const named = secrets.filter((name) => !needsValue(known.get(name)?.row.value));
  const shown: Required<Pick<TypedAuth, 'values' | 'grant'>> & Pick<TypedAuth, 'credentials'> = {
    credentials: start.credentials ?? initialCredentials(scheme),
    values: {
      ...Object.fromEntries(named.map((name) => [name, `{{${name}}}`])),
      ...start.values,
    },
    grant: start.grant ?? {},
  };
  function put(patch: Partial<TypedAuth>, origin = destination) {
    store.put(item, keyOf(origin), {
      credentials: scheme && shown.credentials,
      values: start.values ?? {},
      grant: start.grant,
      ...patch,
      origin,
      at: Date.now(),
    });
    dropUnbound(origin);
  }
  /** What was typed without an origin has gone to its first one, and never goes to a second. */
  function dropUnbound(origin: string) {
    if (origin && entries[keyOf('')]) store.put(item, keyOf(''), null);
  }

  const fill = (text: string) => fillText(text, variables);
  /** Everything this sign-in needs, or nothing while the send still has to ask. */
  function ready() {
    if (!destination || !held) return;
    const values = secrets.map((name) => fill(held.values[name] ?? ''));
    if (values.some((value) => needsValue(value))) return;
    const filled = fillAll(held.credentials ?? {}, variables);
    // An option whose variable is missing is asked about, never left out.
    if (Object.keys(filled).some((name) => filled[name] === undefined && held.credentials?.[name]))
      return;
    const credentials = scheme && readyCredentials(scheme, filled);
    if (scheme && !credentials) return;
    return {
      credentials,
      once: secrets.map((name, i) => ({
        key: name,
        value: values[i] ?? '',
        description: '',
        enabled: true,
      })),
    };
  }
  return {
    ...shown,
    destination,
    /** Whether a confirmed send leaves something to keep here. */
    keeps: !!scheme || secrets.length > 0,
    moved,
    error: store.error,
    setCredentials: (credentials: Credentials) => put({ credentials }),
    /** Puts a new token beside what is typed by then, for the origin it was asked for. */
    receive: (accessToken: string) => {
      store.change(item, keyOf(destination), (now) => ({
        values: {},
        grant: start.grant,
        ...(now ?? held),
        origin: destination,
        at: Date.now(),
        credentials: { ...(now?.credentials ?? shown.credentials), accessToken },
      }));
      dropUnbound(destination);
    },
    /** `instead` is the name this one takes the place of. */
    setValue: (name: string, value: string, instead = name) => {
      const others = Object.entries(start.values ?? {}).filter(
        ([key]) => key !== instead && secrets.includes(key),
      );
      put({ values: { ...Object.fromEntries(others), [name]: value } });
    },
    setGrant: (grant: Record<string, string>) => put({ grant }),
    fill,
    ready,
    /** Ties what was typed before the URL was known to where it goes first. */
    bind: () => held && !held.origin && put({}),
    /** Keeps what a person confirmed for `origin`, so its next send does not ask again. */
    remember: (origin: string, credentials?: Credentials, values: Record<string, string> = {}) => {
      const own = secrets.flatMap((name) => (values[name] ? [[name, values[name]]] : []));
      if (scheme || own.length) put({ credentials, values: Object.fromEntries(own) }, origin);
    },
  };
}
export type Typed = ReturnType<typeof useTypedAuth>;
