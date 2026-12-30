import type { ApiAuthScheme, ApiConnection } from '@mesa/core/browser';
import { Input } from '@/components/ui/input';

type Credentials = NonNullable<ApiConnection['credentials']>;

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

const labels = {
  authorizeUrl: 'Authorization URL',
  tokenUrl: 'Token URL',
  clientId: 'Public client ID',
  issuer: 'Issuer',
  audience: 'Audience',
  signingSecret: 'Signing secret (at least 32 bytes)',
  keyId: 'Key ID',
  privateKey: 'RSA private key (Base64 PKCS#8 DER)',
  consumerKey: 'Consumer key',
  consumerSecret: 'Consumer secret',
  token: 'Token',
  tokenSecret: 'Token secret',
  accessToken: 'Access token',
  clientToken: 'Client token',
  clientSecret: 'Client secret',
  hawkId: 'Hawk ID',
  hawkKey: 'Hawk key',
  username: 'Username',
  password: 'Password',
  accessKey: 'Access key ID',
  secretKey: 'Secret access key',
  region: 'AWS region',
  service: 'AWS service',
  sessionToken: 'Session token (optional)',
};

export function CredentialFields({
  credentials,
  change,
}: {
  credentials: Credentials;
  change: (value: Credentials) => void;
}) {
  return Object.entries(credentials).map(([key, value]) => {
    const visible = ['region', 'service', 'authorizeUrl', 'tokenUrl'].includes(key);
    return (
      <label key={key} htmlFor={`credential-${key}`} className="grid gap-1 text-sm">
        {labels[key as keyof typeof labels]}
        <Input
          id={`credential-${key}`}
          className="focus-visible:transition-none"
          type={visible ? 'text' : 'password'}
          autoComplete={visible ? 'off' : 'new-password'}
          spellCheck={false}
          required={key !== 'sessionToken'}
          value={value ?? ''}
          onChange={(event) => {
            const text = event.target.value;
            change({ ...credentials, [key]: key === 'sessionToken' && !text ? undefined : text });
          }}
        />
      </label>
    );
  });
}
