import type { ApiConnection, ApiRequest } from '@mesa/core/browser';

const fields = [
  ['proxy', 'HTTP proxy origin', 'http://proxy.example:8080'],
  ['unixSocket', 'Unix domain socket', 'Absolute path on This Mac'],
  ['privateCa', 'Private CA file', 'Absolute path on This Mac'],
  ['clientCert', 'Client certificate with key', 'Absolute path on This Mac'],
] as const;

export type Material = Pick<ApiConnection, (typeof fields)[number][0]>;

/** What the settings of these requests ask for at send time: key, label and example.
 * A protocol client connects by itself, so it takes only the CA. */
export function connectionFields(requests: ApiRequest[]) {
  return fields.filter(([key]) =>
    requests.some((r) => (!r.client || key === 'privateCa') && r.settings[key]),
  );
}
