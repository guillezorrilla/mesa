import type { ApiAuthScheme, ApiConnection, ApiPair } from '@mesa/core/browser';

export const schemeLabels = {
  basic: 'Basic',
  digest: 'Digest',
  ntlm: 'NTLM',
  awsSigV4: 'AWS Signature V4',
  jwt: 'JWT (HS256)',
  oauth1: 'OAuth 1.0 (HMAC-SHA1)',
  oauth2: 'OAuth 2.0 access token',
  oauth2Pkce: 'Local OAuth 2.0 (PKCE)',
  hawk: 'Hawk (SHA-256)',
  edgeGrid: 'Akamai EdgeGrid',
  asap: 'ASAP (RS256)',
} satisfies Record<ApiAuthScheme, string>;

// Keep recognizing a custom API key header after the user renames X-API-Key.
export const KEY_NOTE = 'API key authorization';

export const namesAuthorization = (row: ApiPair) =>
  row.key.trim().toLowerCase() === 'authorization';
export const isAuth = (row: ApiPair) =>
  row.enabled &&
  (namesAuthorization(row) ||
    row.key.trim().toLowerCase() === 'x-api-key' ||
    row.description === KEY_NOTE);

export type Credentials = NonNullable<ApiConnection['credentials']>;

export function initialCredentials(scheme?: ApiAuthScheme): Credentials | undefined {
  if (!scheme) return;
  switch (scheme) {
    case 'jwt':
      return { issuer: '', audience: '', signingSecret: '' };
    case 'asap':
      return { issuer: '', audience: '', keyId: '', privateKey: '' };
    case 'oauth1':
      return { consumerKey: '', consumerSecret: '', token: '', tokenSecret: '' };
    case 'oauth2Pkce':
      return { authorizeUrl: '', tokenUrl: '', clientId: '' };
    case 'oauth2':
      return { accessToken: '' };
    case 'hawk':
      return { hawkId: '', hawkKey: '' };
    case 'edgeGrid':
      return { clientToken: '', clientSecret: '', accessToken: '' };
    case 'awsSigV4':
      return { accessKey: '', secretKey: '', region: '', service: '', sessionToken: undefined };
    default:
      return { username: '', password: '' };
  }
}
