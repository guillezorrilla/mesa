import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { Credentials } from './send/authorization';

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
      <Label key={key} htmlFor={`credential-${key}`} className="grid gap-1 text-sm">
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
      </Label>
    );
  });
}
