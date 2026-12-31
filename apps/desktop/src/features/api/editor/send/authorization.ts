import type { ApiAuthScheme, ApiPair, ApiRequest } from '@mesa/core/browser';
import { decodePair, queryParams, withParams } from '../queryParams';

export const schemeLabels = {
  basic: 'Basic Auth',
  digest: 'Digest Auth',
  hawk: 'Hawk Authentication',
  jwt: 'JWT Bearer',
  oauth1: 'OAuth 1.0',
  oauth2: 'OAuth 2.0',
  oauth2Pkce: 'OAuth 2.0 (local PKCE)',
  edgeGrid: 'Akamai EdgeGrid',
  asap: 'ASAP (Atlassian)',
  awsSigV4: 'AWS Signature',
  ntlm: 'NTLM Authentication',
} satisfies Record<ApiAuthScheme, string>;

// Keep recognizing a custom API key header after the user renames X-API-Key.
export const KEY_NOTE = 'API key authorization';

export const namesAuthorization = (row: ApiPair) =>
  row.key.trim().toLowerCase() === 'authorization';
const isKey = (row: Pick<ApiPair, 'enabled' | 'description'>) =>
  row.enabled && row.description === KEY_NOTE;
export const isAuth = (row: ApiPair) =>
  row.enabled &&
  (namesAuthorization(row) || row.key.trim().toLowerCase() === 'x-api-key' || isKey(row));

/** The API key a request sends as a query parameter. */
export function queryKey(request: ApiRequest): ApiPair | undefined {
  const row = queryParams(request).find(isKey);
  if (!row) return;
  const { key, value, enabled, description } = decodePair(row);
  return { key, value, enabled, description };
}

export const withoutQueryKey = (request: ApiRequest) =>
  queryKey(request)
    ? withParams(
        request,
        queryParams(request).filter((row) => !isKey(row)),
      )
    : request;
