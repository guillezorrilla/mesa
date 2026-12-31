import type { ApiAuthScheme, ApiConnection } from '@mesa/core/browser';
import { needsValue } from '../variables/scope';

export type Credentials = NonNullable<ApiConnection['credentials']>;

export type CredentialField = {
  key: string;
  label: string;
  /** Masked text when absent. */
  kind?: 'text' | 'number' | 'json' | 'check' | 'select';
  /** The first is what Mesa uses when none is picked. */
  options?: readonly string[];
  placeholder?: string;
  /** A send can go without it. */
  optional?: boolean;
  advanced?: boolean;
  /** Emptied text is a choice of its own, not an absent value. */
  blank?: boolean;
  when?: (values: Credentials) => boolean;
};

const signed = ['HS', 'RS', 'PS', 'ES'].flatMap((kind) =>
  ['256', '384', '512'].map((size) => kind + size),
);
/** ECDSA with P-521 is not in the signer Mesa uses. */
const algorithms = signed.filter((name) => name !== 'ES512');
const shared = ({ algorithm }: Credentials) => !algorithm || `${algorithm}`.startsWith('HS');
const rsa = ({ signatureMethod }: Credentials) => `${signatureMethod}`.startsWith('RSA');
const optional = { kind: 'text', optional: true, advanced: true } as const;
const prefix = {
  key: 'headerPrefix',
  label: 'Header prefix',
  kind: 'text',
  placeholder: 'Bearer',
  optional: true,
  blank: true,
  when: ({ query }: Credentials) => !query,
} as const;
const login: CredentialField[] = [
  { key: 'username', label: 'Username', kind: 'text' },
  { key: 'password', label: 'Password' },
];
const moment = [
  { ...optional, key: 'timestamp', label: 'Timestamp', placeholder: 'Set at each send' },
  { ...optional, key: 'nonce', label: 'Nonce', placeholder: 'Set at each send' },
];

export const schemeFields: Record<ApiAuthScheme, CredentialField[]> = {
  basic: login,
  digest: login,
  ntlm: [...login, { ...optional, key: 'domain', label: 'Domain', placeholder: 'HARBOR' }],
  awsSigV4: [
    { key: 'accessKey', label: 'Access key', kind: 'text' },
    { key: 'secretKey', label: 'Secret key' },
    { key: 'region', label: 'AWS region', kind: 'text', placeholder: 'us-east-1' },
    { key: 'service', label: 'Service name', kind: 'text', placeholder: 'execute-api' },
    { key: 'sessionToken', label: 'Session token', optional: true },
  ],
  jwt: [
    { key: 'algorithm', label: 'Algorithm', kind: 'select', options: algorithms, optional: true },
    { key: 'signingKey', label: 'Secret', when: shared },
    {
      key: 'signingKey',
      label: 'Private key',
      placeholder: 'PKCS#8 in PEM format',
      when: (values) => !shared(values),
    },
    {
      key: 'keyBase64',
      label: 'Secret Base64 encoded',
      kind: 'check',
      optional: true,
      when: shared,
    },
    { key: 'payload', label: 'Payload', kind: 'json', placeholder: '{"sub": "harbor"}' },
    { ...prefix, advanced: true },
    { key: 'headers', label: 'JWT headers', kind: 'json', optional: true, advanced: true },
  ],
  oauth1: [
    {
      key: 'signatureMethod',
      label: 'Signature method',
      kind: 'select',
      options: ['HMAC-SHA1', 'HMAC-SHA256', 'HMAC-SHA512', 'RSA-SHA256', 'RSA-SHA512', 'PLAINTEXT'],
      optional: true,
    },
    { key: 'consumerKey', label: 'Consumer key', kind: 'text' },
    { key: 'consumerSecret', label: 'Consumer secret', optional: true, when: (v) => !rsa(v) },
    { key: 'privateKey', label: 'Private key', placeholder: 'PKCS#8 in PEM format', when: rsa },
    { key: 'token', label: 'Access token', optional: true },
    { key: 'tokenSecret', label: 'Token secret', optional: true, when: (v) => !rsa(v) },
    { ...optional, key: 'callback', label: 'Callback URL' },
    { ...optional, key: 'verifier', label: 'Verifier' },
    ...moment,
    { ...optional, key: 'version', label: 'Version', placeholder: '1.0' },
    { ...optional, key: 'realm', label: 'Realm', placeholder: 'harbor@example.com' },
    { ...optional, key: 'bodyHash', label: 'Include body hash', kind: 'check' },
  ],
  oauth2: [{ key: 'accessToken', label: 'Access token' }, prefix],
  oauth2Pkce: [
    { key: 'authorizeUrl', label: 'Authorization URL', kind: 'text' },
    { key: 'tokenUrl', label: 'Token URL', kind: 'text' },
    { key: 'clientId', label: 'Public client ID', kind: 'text' },
  ],
  hawk: [
    { key: 'hawkId', label: 'Hawk Auth ID', kind: 'text' },
    { key: 'hawkKey', label: 'Hawk Auth key' },
    {
      key: 'algorithm',
      label: 'Algorithm',
      kind: 'select',
      options: ['sha256', 'sha1'],
      optional: true,
    },
    ...moment,
    { ...optional, key: 'ext', label: 'ext', placeholder: 'e.g. some-app-extra-data' },
    { ...optional, key: 'app', label: 'app' },
    { ...optional, key: 'dlg', label: 'dlg', when: ({ app }) => !!app },
    { ...optional, key: 'payloadHash', label: 'Include payload hash', kind: 'check' },
  ],
  edgeGrid: [
    { key: 'accessToken', label: 'Access token' },
    { key: 'clientToken', label: 'Client token' },
    { key: 'clientSecret', label: 'Client secret' },
    { ...optional, key: 'nonce', label: 'Nonce', placeholder: 'Set at each send' },
    { ...optional, key: 'timestamp', label: 'Timestamp', placeholder: '20261231T10:00:00+0000' },
    { ...optional, key: 'headersToSign', label: 'Headers to sign', placeholder: 'X-Reef, X-Tide' },
    { ...optional, key: 'maxBody', label: 'Max body size', kind: 'number', placeholder: '131072' },
  ],
  asap: [
    {
      key: 'algorithm',
      label: 'Algorithm',
      kind: 'select',
      options: algorithms.filter((name) => !name.startsWith('HS')),
      optional: true,
    },
    { key: 'issuer', label: 'Issuer', kind: 'text' },
    { key: 'audience', label: 'Audience', kind: 'text' },
    { key: 'keyId', label: 'Key ID', kind: 'text' },
    { key: 'privateKey', label: 'Private key', placeholder: 'PKCS#8 in PEM format' },
    { ...optional, key: 'subject', label: 'Subject' },
    { ...optional, key: 'expires', label: 'Expiry', kind: 'number', placeholder: '60 seconds' },
    { ...optional, key: 'claims', label: 'Additional claims', kind: 'json' },
  ],
};

/** Where a scheme can put what it makes: the credential's `query` value for each. */
export const placements: Partial<Record<ApiAuthScheme, { url: string; on: string | true }>> = {
  awsSigV4: { url: 'Request URL', on: true },
  jwt: { url: 'Query param', on: 'token' },
  oauth1: { url: 'Request body or URL', on: true },
  oauth2: { url: 'Request URL', on: true },
};

export const shownFields = (scheme: ApiAuthScheme, values: Credentials) =>
  schemeFields[scheme].filter((field) => field.when?.(values) ?? true);

export function initialCredentials(scheme?: ApiAuthScheme): Credentials | undefined {
  if (!scheme) return;
  const needed = shownFields(scheme, {}).filter((field) => !field.optional);
  return Object.fromEntries(needed.map(({ key, kind }) => [key, kind === 'json' ? '{}' : '']));
}

/** What the scheme's own fields hold now, without one a changed algorithm has hidden. */
export function readyCredentials(scheme: ApiAuthScheme, values: Credentials) {
  const shown = shownFields(scheme, values);
  if (shown.some(({ key, optional }) => !optional && needsValue(`${values[key] ?? ''}`))) return;
  const keys = new Set([...shown.map(({ key }) => key), ...(placements[scheme] ? ['query'] : [])]);
  return Object.fromEntries(Object.entries(values).filter(([key]) => keys.has(key)));
}
