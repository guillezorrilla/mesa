import type { ApiTokenAsk } from '@mesa/core/browser';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { AuthRow } from './AuthFrame';
import { SecretInput } from './SecretInput';
import type { Typed } from './send/useTypedAuth';
import { useNewToken } from './useNewToken';

type Grant = Exclude<ApiTokenAsk['grant'], 'refreshToken'> | 'pkce';
const grants: [Grant, string][] = [
  ['authorizationCode', 'Authorization Code'],
  ['pkce', 'Authorization Code (With PKCE)'],
  ['password', 'Password Credentials'],
  ['clientCredentials', 'Client Credentials'],
];
type Row = [key: string, label: string, placeholder: string, secret?: boolean];

function rowsOf(grant: string): Row[] {
  const browser = grant === 'authorizationCode' || grant === 'pkce';
  return [
    ...(browser
      ? ([
          ['callback', 'Callback URL', 'http://127.0.0.1:8976/callback'],
          ['authorizeUrl', 'Auth URL', 'https://example.com/login/oauth/authorize'],
        ] satisfies Row[])
      : []),
    ['tokenUrl', 'Access Token URL', 'https://example.com/login/oauth/access_token'],
    ['clientId', 'Client ID', 'Client ID'],
    ['clientSecret', 'Client Secret', 'Client Secret', true],
    ...(grant === 'password'
      ? ([
          ['username', 'Username', 'Username'],
          ['password', 'Password', 'Password', true],
        ] satisfies Row[])
      : []),
    ['scope', 'Scope', 'e.g. read:org'],
    ...(browser ? ([['state', 'State', 'Set at each sign-in']] satisfies Row[]) : []),
  ];
}

/** Gets an OAuth 2 token from the provider and puts it in the access token field. */
export function TokenForm({ typed, id }: { typed: Typed; id: string }) {
  const { grant: form } = typed;
  const token = useNewToken(typed);
  const [refused, refuse] = useState('');
  const kind = form.grant ?? 'authorizationCode';
  const set = (key: string, value: string) => {
    refuse('');
    typed.setGrant({ ...form, [key]: value });
  };
  const rows = rowsOf(kind);
  function submit() {
    const values = Object.fromEntries(
      rows.map(([key]) => [
        key,
        typed.fill(form[key] ?? (key === 'callback' ? 'http://127.0.0.1:8976/callback' : '')),
      ]),
    );
    const missing = rows.find(([key]) => values[key] === undefined);
    if (missing) return refuse(`Define the variable in ${missing[1]} first.`);
    token.get({
      ...(values as Pick<ApiTokenAsk, 'tokenUrl' | 'clientId'>),
      grant: kind === 'pkce' ? 'authorizationCode' : (kind as ApiTokenAsk['grant']),
      pkce: kind === 'pkce',
      clientInBody: form.client === 'body',
    });
  }
  const field = (key: string) => ({
    id: `${id}token-${key}`,
    size: 'sm' as const,
    value: form[key] ?? (key === 'callback' ? 'http://127.0.0.1:8976/callback' : ''),
    onChange: (event: { target: { value: string } }) => set(key, event.target.value),
  });
  return (
    <section aria-label="Configure new token" className="grid gap-4 border-t pt-4">
      <h4 className="font-semibold">Configure new token</h4>
      <AuthRow title="Grant type" htmlFor={`${id}token-grant`}>
        <NativeSelect {...field('grant')} value={kind}>
          {grants.map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </NativeSelect>
      </AuthRow>
      {rows.map(([key, label, placeholder, secret]) => (
        <AuthRow key={key} title={label} htmlFor={`${id}token-${key}`}>
          {secret ? (
            <SecretInput {...field(key)} placeholder={placeholder} />
          ) : (
            <Input
              {...field(key)}
              placeholder={placeholder}
              autoComplete="off"
              spellCheck={false}
              className="focus-visible:transition-none"
            />
          )}
        </AuthRow>
      ))}
      <AuthRow title="Client Authentication" htmlFor={`${id}token-client`}>
        <NativeSelect {...field('client')} value={form.client ?? 'header'}>
          <option value="header">Send as Basic Auth header</option>
          <option value="body">Send client credentials in body</option>
        </NativeSelect>
      </AuthRow>
      <div className="flex flex-wrap items-center gap-2">
        <Button type="button" size="sm" disabled={token.busy} onClick={submit}>
          {token.busy ? 'Waiting for the provider...' : 'Get new access token'}
        </Button>
        {token.busy && (
          <Button type="button" size="sm" variant="outline" onClick={token.cancel}>
            Cancel
          </Button>
        )}
        {token.refresh && !token.busy && (
          <Button type="button" size="sm" variant="outline" onClick={token.refresh}>
            Refresh token
          </Button>
        )}
        {token.got && !token.busy && (
          <Muted size="xs" role="status">
            {token.got}
          </Muted>
        )}
      </div>
      <ErrorLine className="text-xs">{refused || token.error}</ErrorLine>
      {(kind === 'authorizationCode' || kind === 'pkce') && (
        <Muted size="xs">
          Your browser opens to sign in and returns to the callback URL on this Mac. Register that
          URL with the provider first.
        </Muted>
      )}
    </section>
  );
}
