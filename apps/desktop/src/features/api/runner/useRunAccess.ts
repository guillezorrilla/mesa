import type { ApiCollection, ApiCookie, ApiPair, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import { type Credentials, initialCredentials } from '../editor/send/authorization';
import { connectionFields, type Material } from '../editor/send/connectionFields';
import { placeholder, sendDetails } from '../editor/send/sendDetails';
import { effectiveVariables } from '../editor/variables/scope';

function originOf(request: ApiRequest, variables: ApiPair[]) {
  const known = effectiveVariables(variables);
  try {
    const url = new URL(
      request.url.replace(placeholder, (_, key: string) => known.get(key.trim())?.row.value ?? ''),
    );
    return ['http:', 'https:'].includes(url.protocol) ? url.origin : '';
  } catch {
    return '';
  }
}

/** What the selected requests need privately. It goes to one origin and is dropped with the dialog. */
export function useRunAccess(
  collection: ApiCollection,
  variables: ApiPair[],
  selected: ApiRequest[],
) {
  const details = selected.map((request) => ({
    request,
    ...sendDetails(request, variables, collection.authorization),
  }));
  // The run itself supplies these, from a response or a data row.
  const supplied = new Set([
    'previous',
    ...selected.flatMap(({ runnerHooks: h }) =>
      [h?.input, h?.output, ...(h?.saves ?? [])].flatMap((b) => (b ? [b.name] : [])),
    ),
  ]);
  const names = [...new Set(details.flatMap((d) => d.names))].filter((n) => !supplied.has(n));
  const schemes = [...new Set(details.flatMap((d) => (d.scheme ? [d.scheme] : [])))];
  const scheme = schemes.length === 1 ? schemes[0] : undefined;
  const fields = connectionFields(selected);
  const cookied = selected.some((r) => !r.client && r.settings.cookies);
  const [values, setValues] = useState<Record<string, string>>({});
  const [typed, setTyped] = useState<{ scheme: string; credentials: Credentials }>();
  const [material, setMaterial] = useState<Material>({});
  const [cookies, setCookies] = useState<ApiCookie[]>([]);
  const [origin, setOrigin] = useState<string>();

  const first = details.find((d) => d.scheme || d.names.some((n) => names.includes(n)));
  const destination = origin ?? originOf(first?.request ?? selected[0] ?? empty, variables);
  const credentials =
    typed && typed.scheme === scheme ? typed.credentials : initialCredentials(scheme);
  const once = names.flatMap((key) => {
    const value = Object.hasOwn(values, key) ? values[key] : '';
    return value ? [{ key, value, description: '', enabled: true }] : [];
  });
  const used = !!(once.length || scheme || fields.length || cookied);
  return {
    needed: !!(names.length || schemes.length || fields.length || cookied),
    mixed: schemes.length > 1,
    names,
    values,
    setValue: (key: string, value: string) => setValues({ ...values, [key]: value }),
    credentials,
    setCredentials: (next: Credentials) => scheme && setTyped({ scheme, credentials: next }),
    fields,
    material,
    setMaterial,
    cookied,
    cookies,
    setCookies,
    destination,
    setOrigin,
    typed: !!(once.length || typed || cookies.length || Object.values(material).some(Boolean)),
    /** Nothing is confirmed for a run that needs nothing private. */
    plan: used
      ? { once, connection: { ...material, origin: destination, credentials, cookies } }
      : undefined,
  };
}

const empty = { url: '' } as ApiRequest;

export type RunAccess = ReturnType<typeof useRunAccess>;
