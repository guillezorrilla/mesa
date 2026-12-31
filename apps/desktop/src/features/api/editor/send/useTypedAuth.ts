import type { ApiAuthScheme, ApiPair, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import { needsValue } from '../variables/scope';
import { destinationFor } from './destination';
import { fillAll, fillText } from './fillText';
import { type Credentials, initialCredentials, readyCredentials } from './schemes';

/** Credentials typed in the Authorization tab, for the one origin they were typed for. */
export type TypedAuth = {
  origin: string;
  credentials?: Credentials;
  /** By variable name: a token or key whose header is saved as `{{name}}`. */
  values: Record<string, string>;
  /** How to get a new OAuth 2 token. */
  grant?: Record<string, string>;
};

/** Held in memory until API Studio closes. Nothing here is saved, exported or logged. */
export function useTypedStore() {
  const [all, setAll] = useState<Record<string, TypedAuth>>({});
  return {
    of: (key: string): TypedAuth | undefined => all[key],
    put: (key: string, next: TypedAuth) => setAll((old) => ({ ...old, [key]: next })),
    /** Changes what is held now, for an answer that comes later than the render it was asked in. */
    change: (key: string, next: (now?: TypedAuth) => TypedAuth | undefined) =>
      setAll((old) => {
        const entry = next(old[key]);
        return entry ? { ...old, [key]: entry } : old;
      }),
  };
}
export type TypedStore = ReturnType<typeof useTypedStore>;

/** What `owner` holds for this request's sign-in, and what a send can take from it. */
export function useTypedAuth(
  store: TypedStore,
  owner: string[],
  request: ApiRequest,
  variables: ApiPair[],
  { scheme, secrets }: { scheme?: ApiAuthScheme; secrets: string[] },
) {
  const key = JSON.stringify([...owner, scheme]);
  const destination = destinationFor(request, variables);
  const entry = store.of(key);
  // Another environment or an edited URL must never receive what was typed for the old one.
  const moved = entry?.origin && entry.origin !== destination ? entry.origin : undefined;
  const held = moved ? undefined : entry;
  const put = (patch: Partial<TypedAuth>) =>
    store.put(key, { values: {}, ...held, ...patch, origin: destination });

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
    destination,
    moved,
    held,
    credentials: held?.credentials ?? initialCredentials(scheme),
    setCredentials: (credentials: Credentials) => put({ credentials }),
    /** Puts a new token beside what is typed by then, unless that is for another origin. */
    receive: (accessToken: string) =>
      store.change(key, (now) =>
        now?.origin && now.origin !== destination
          ? undefined
          : {
              values: {},
              origin: destination,
              ...now,
              credentials: { ...(now?.credentials ?? initialCredentials(scheme)), accessToken },
            },
      ),
    values: held?.values ?? {},
    setValue: (name: string, value: string) => put({ values: { ...held?.values, [name]: value } }),
    grant: held?.grant ?? {},
    setGrant: (grant: Record<string, string>) => put({ grant }),
    fill,
    ready,
    /** Ties what was typed before the URL was known to where it goes first. */
    bind: () => held && !held.origin && put({}),
  };
}
export type Typed = ReturnType<typeof useTypedAuth>;
