import type { ApiCollection, ApiCookie, ApiPair, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import { connectionFields, type Material } from '../editor/send/connectionFields';
import { destinationFor } from '../editor/send/destination';
import { fillAll, fillText } from '../editor/send/fillText';
import { type Credentials, initialCredentials } from '../editor/send/schemes';
import { sendDetails } from '../editor/send/sendDetails';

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
      [h?.input, h?.output, ...(h?.saves ?? []), ...(h?.sets ?? [])].flatMap((b) =>
        b ? [b.name] : [],
      ),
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
  const destination = origin ?? destinationFor(first?.request ?? selected[0] ?? empty, variables);
  const credentials =
    typed && typed.scheme === scheme ? typed.credentials : initialCredentials(scheme);
  const once = names.flatMap((key) => {
    const value = fillText((Object.hasOwn(values, key) && values[key]) || '', variables);
    return value ? [{ key, value, description: '', enabled: true }] : [];
  });
  const needed = !!(names.length || schemes.length || fields.length || cookied);
  const filled = credentials && fillAll(credentials, variables);
  return {
    variables,
    /** A variable named here has no value, so its name would be sent in place of one. */
    unknown:
      names.some((name) => fillText(values[name] ?? '', variables) === undefined) ||
      Object.entries(filled ?? {}).some(([k, v]) => v === undefined && credentials?.[k]),
    needed,
    mixed: schemes.length > 1,
    names,
    values,
    setValue: (key: string, value: string) => setValues({ ...values, [key]: value }),
    scheme,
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
    /** The origin counts even when a data column supplies the value. */
    plan: needed
      ? {
          once,
          connection: {
            ...material,
            origin: destination,
            credentials:
              filled &&
              Object.fromEntries(Object.entries(filled).filter(([, v]) => v !== undefined)),
            cookies,
          },
        }
      : undefined,
  };
}

const empty = { url: '' } as ApiRequest;

export type RunAccess = ReturnType<typeof useRunAccess>;
