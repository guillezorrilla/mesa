import type {
  ApiAuthScheme,
  ApiConnection,
  ApiCookie,
  ApiPair,
  ApiRequest,
} from '@mesa/core/browser';
import { useState } from 'react';
import { protocolScheme } from '../../protocol/client';
import { effectiveVariables, needsValue } from '../variables/scope';
import { initialCredentials } from './authorization';
import { namesIn, placeholder } from './sendDetails';

/** What one send is given: its values, credentials and connection, dropped when the destination moves. */
export function useSendValues(
  request: ApiRequest,
  variables: ApiPair[],
  names: string[],
  scheme?: ApiAuthScheme,
) {
  const [credentials, setCredentials] = useState(() => initialCredentials(scheme));
  const [cookies, setCookies] = useState<ApiCookie[]>([]);
  const [material, setMaterial] = useState<Partial<ApiConnection>>({});
  const fields = (
    [
      ['proxy', 'HTTP proxy origin'],
      ['privateCa', 'Private CA file'],
      ['clientCert', 'Client certificate with key'],
    ] as const
  ).filter(([key]) => !request.client && request.settings[key]);
  const [inputs, setInputs] = useState<Record<string, string>>({});
  const extra = names.map((key) => ({
    key,
    value: Object.hasOwn(inputs, key) ? (inputs[key] ?? '') : '',
    description: '',
    enabled: true,
  }));
  const map = effectiveVariables([...variables, ...extra]);
  const urlNames = new Set(namesIn(request.url));
  const protocol = protocolScheme(request.client);
  function origin(values: Record<string, string>, omit?: string) {
    try {
      const url = new URL(
        request.url.replace(placeholder, (_, raw: string) => {
          const key = raw.trim();
          if (key === omit) return '';
          return Object.hasOwn(values, key) ? (values[key] ?? '') : (map.get(key)?.row.value ?? '');
        }),
      );
      if (
        (protocol ? url.protocol === protocol : ['http:', 'https:'].includes(url.protocol)) &&
        !url.username &&
        !url.password
      )
        return protocol === 'mqtt:' || protocol === 'kafka:'
          ? `${protocol}//${url.host}`
          : url.origin;
    } catch {
      // A base URL can be one of the missing values.
    }
    return '';
  }
  const destination = origin(inputs);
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
  const ready = !(
    !destination ||
    (credentials &&
      Object.entries(credentials).some(
        ([key, value]) => key !== 'sessionToken' && needsValue(value),
      )) ||
    extra.some((v) => needsValue(v.value)) ||
    fields.some(([key]) => !material[key]) ||
    cookies.some((c) => !c.key || !c.path.startsWith('/'))
  );
  return {
    destination,
    protocol,
    urlNames,
    extra,
    setValue,
    credentials,
    setCredentials,
    cookies,
    setCookies,
    fields,
    material,
    setMaterial,
    ready,
  };
}
