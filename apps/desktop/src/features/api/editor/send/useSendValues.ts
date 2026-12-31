import type {
  ApiAuthScheme,
  ApiCertificates,
  ApiConnection,
  ApiCookie,
  ApiPair,
  ApiRequest,
} from '@mesa/core/browser';
import { useState } from 'react';
import { needsValue, referenceIn } from '../variables/scope';
import { connectionFields } from './connectionFields';
import { destinationFor } from './destination';
import { fillAll, fillText } from './fillText';
import { initialCredentials, readyCredentials } from './schemes';
import { namesIn } from './sendDetails';
import type { TypedAuth } from './useTypedStore';

/** What one send is given: its values, credentials and connection, dropped when the destination moves. */
export function useSendValues(
  request: ApiRequest,
  variables: ApiPair[],
  names: string[],
  scheme?: ApiAuthScheme,
  certificates: ApiCertificates[] = [],
  /** What the Authorization tab already holds for this destination. */
  typed?: Pick<TypedAuth, 'credentials' | 'values'>,
) {
  const [credentials, setCredentials] = useState(
    () => typed?.credentials ?? initialCredentials(scheme),
  );
  const [cookies, setCookies] = useState<ApiCookie[]>([]);
  const [material, setMaterial] = useState<Partial<ApiConnection>>({});
  const fields = connectionFields([request]);
  // A header's own variable without a value is asked for, not shown as an unknown one.
  const [inputs, setInputs] = useState<Record<string, string>>(() =>
    Object.fromEntries(
      Object.entries(typed?.values ?? {}).filter(
        ([name, value]) => referenceIn(value) !== name || fillText(value, variables) !== undefined,
      ),
    ),
  );
  const extra = names.map((key) => ({
    key,
    value: Object.hasOwn(inputs, key) ? (inputs[key] ?? '') : '',
    description: '',
    enabled: true,
  }));
  const urlNames = new Set(namesIn(request.url));
  const origin = (values: Record<string, string>, omit?: string) =>
    destinationFor(request, [...variables, ...extra], values, omit);
  const destination = origin(inputs);
  const kept = certificates.find((row) => row.origin === destination);
  const has = (key: string) =>
    (key === 'privateCa' && !!kept?.privateCa) || (key === 'clientCert' && !!kept?.clientCert);
  function setValue(name: string, value: string) {
    const next = { ...inputs, [name]: value };
    const target = urlNames.has(name) ? origin(next) : destination;
    if (target !== destination) {
      setCredentials(initialCredentials(scheme));
      setCookies([]);
      setMaterial({});
      // Keep only the inputs that form the origin itself, such as host and port.
      for (const key of Object.keys(inputs)) {
        if (key === name) continue;
        if (
          !urlNames.has(key) ||
          (destination && origin(inputs, key) === destination) ||
          (target && origin(next, key) === target)
        )
          delete next[key];
      }
    }
    setInputs(next);
  }
  // As in the Authorization tab, a value can name a variable. One in the URL is checked as typed.
  const once = extra.map((row) => ({
    ...row,
    value: urlNames.has(row.key) ? row.value : (fillText(row.value, variables) ?? ''),
  }));
  const complete =
    scheme && credentials && readyCredentials(scheme, fillAll(credentials, variables));
  const unknown = [
    ...Object.values(credentials ?? {}),
    ...extra.filter((row) => !urlNames.has(row.key)).map((row) => row.value),
  ].some((value) => typeof value === 'string' && fillText(value, variables) === undefined);
  const ready = !(
    !destination ||
    unknown ||
    (scheme && !complete) ||
    once.some((v) => needsValue(v.value)) ||
    fields.some(([key]) => !material[key] && !has(key)) ||
    cookies.some((c) => !c.key || !c.path.startsWith('/'))
  );
  return {
    destination,
    urlNames,
    inputs,
    extra,
    once,
    unknown,
    setValue,
    credentials,
    complete,
    setCredentials,
    cookies,
    setCookies,
    fields,
    material,
    setMaterial,
    has,
    ready,
  };
}
