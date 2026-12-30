import type { ApiAuthScheme, ApiConnection } from '@mesa/core/browser';
import { Input } from '@/components/ui/input';

type Credentials = NonNullable<ApiConnection['credentials']>;

export function initialCredentials(scheme?: ApiAuthScheme): Credentials | undefined {
  if (!scheme) return;
  return scheme === 'awsSigV4'
    ? { accessKey: '', secretKey: '', region: '', service: '', sessionToken: undefined }
    : { username: '', password: '' };
}

const labels = {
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
    const visible = key === 'region' || key === 'service';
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
