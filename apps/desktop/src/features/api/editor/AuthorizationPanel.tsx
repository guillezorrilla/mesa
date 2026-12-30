import type { ApiAuthScheme, ApiPair, ApiRequest } from '@mesa/core/browser';
import { useId, useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';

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

type Kind = 'none' | 'bearer' | 'encoded' | 'key' | 'signed';

// Keep recognizing a custom API key header after the user renames X-API-Key.
const KEY_NOTE = 'API key authorization';
const start: Record<Exclude<Kind, 'none'>, Pick<ApiPair, 'key' | 'value' | 'description'>> = {
  signed: { key: 'Authorization', value: '{{signedHeader}}', description: 'Signed authorization' },
  bearer: { key: 'Authorization', value: 'Bearer {{token}}', description: '' },
  encoded: { key: 'Authorization', value: 'Basic {{basicAuth}}', description: '' },
  key: { key: 'X-API-Key', value: '{{apiKey}}', description: KEY_NOTE },
};
const guides = {
  signed: 'the complete precomputed Authorization header value, including its scheme',
  bearer: 'the access token, including a JWT or OAuth 2 access token, without the word Bearer',
  encoded: 'username:password already encoded as Base64, without the word Basic',
  key: 'the API key',
};

const namesAuthorization = (row: ApiPair) => row.key.trim().toLowerCase() === 'authorization';
export const isAuth = (row: ApiPair) =>
  row.enabled &&
  (namesAuthorization(row) ||
    row.key.trim().toLowerCase() === 'x-api-key' ||
    row.description === KEY_NOTE);

function read(row: ApiPair) {
  const match = /^(?:(bearer|basic)\s+)?\{\{\s*([^{}\s][^{}]*)\}\}$/i.exec(row.value.trim());
  if (!match?.[2] || (match[1] && !namesAuthorization(row))) return;
  const scheme = match[1]?.toLowerCase();
  const kind =
    row.description === 'Signed authorization'
      ? 'signed'
      : scheme === 'basic'
        ? 'encoded'
        : scheme === 'bearer'
          ? scheme
          : 'key';
  return { row, kind, variable: match[2].trim() } as const;
}

const bare = (text: string) => text.trim().replace(/^\{\{\s*|\s*\}\}$/g, '');
// shortcut: the length limit stops most pasted secrets, not a short password; pick from the
// defined variables once the panel is given them.
const isVariable = (name: string) => /^[A-Za-z_][\w.-]{0,31}$/.test(name);
const isHeader = (name: string) =>
  /^[!#$%&'*+.^_`|~\w-]+$/.test(name) && !/^(host|content-length|transfer-encoding)$/i.test(name);

function NameField({
  id,
  value,
  clean,
  valid,
  problem,
  onChange,
}: {
  id: string;
  value: string;
  clean: (text: string) => string;
  valid: (name: string) => boolean;
  problem: string;
  onChange: (name: string) => void;
}) {
  const [draft, edit] = useState<{ original: string; text: string }>();
  const invalid = draft !== undefined && !valid(clean(draft.text));
  return (
    <div className="w-56 space-y-1">
      <Input
        id={id}
        size="sm"
        className="font-mono focus-visible:transition-none"
        autoComplete="off"
        spellCheck={false}
        value={draft?.text ?? value}
        aria-invalid={invalid}
        aria-describedby={invalid ? `${id}problem` : undefined}
        onChange={(e) => {
          const text = e.target.value;
          const original = draft?.original ?? value;
          edit({ original, text });
          // Refused text may be a secret, so not even its start is kept.
          onChange(valid(clean(text)) ? clean(text) : original);
        }}
        onBlur={() => edit(undefined)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
          if (e.key === 'Escape' && draft) {
            onChange(draft.original);
            e.stopPropagation();
            edit(undefined);
          }
        }}
      />
      {invalid && (
        <ErrorLine id={`${id}problem`} className="text-xs">
          {problem}
        </ErrorLine>
      )}
    </div>
  );
}

export function AuthorizationPanel({
  headers,
  auth,
  headersOnly = false,
  inherited,
  onChange,
}: {
  headers: ApiPair[];
  auth?: ApiRequest['auth'];
  headersOnly?: boolean;
  inherited?: string;
  onChange: (headers: ApiPair[], scheme?: ApiAuthScheme | 'inherit') => void;
}) {
  const id = useId();
  const rows = headers.filter(isAuth);
  const chosen = rows.length === 1 && rows[0] ? read(rows[0]) : undefined;
  const custom = rows.length > 0 && !chosen;

  function put(next?: ApiPair, scheme?: ApiAuthScheme | 'inherit') {
    const others = headers.filter((row) => !isAuth(row));
    const at = headers.findIndex(isAuth);
    if (next) others.splice(at < 0 ? others.length : at, 0, next);
    onChange(others, scheme);
  }

  return (
    <SettingSection
      id={id}
      title="Authorization"
      description="Credentials are entered when you send and discarded afterwards."
      note={
        auth === 'awsSigV4'
          ? 'Enter the AWS keys, region and service when you send. Include a session token for temporary keys.'
          : auth === 'basic' || auth === 'digest' || auth === 'ntlm'
            ? 'Enter a username and password when you send. Support depends on the installed curl.'
            : chosen && (
                <>
                  Enter <code className="font-mono text-foreground">{chosen.variable}</code> when
                  prompted. Use {guides[chosen.kind]}. The request saves only the variable's name,
                  never its value.
                </>
              )
      }
    >
      {(auth === 'oauth1' || auth === 'hawk' || auth === 'edgeGrid') && (
        <p className="px-4 pt-3">Signing is available for requests without a body.</p>
      )}
      {auth === 'blocked' && (
        <ErrorLine>Imported authorization is unavailable. Choose a type before sending.</ErrorLine>
      )}
      {auth === 'inherit' && <p className="px-4 pt-3">{inherited}</p>}
      <SettingRow
        title="Type"
        description={
          custom &&
          'Custom authorization. Edit it in Headers or choose a type to replace all authorization headers.'
        }
      >
        <SegmentedControl<Kind | 'custom' | 'inherit' | 'blocked' | ApiAuthScheme>
          label="Authorization type"
          className="w-fit max-w-full flex-wrap"
          value={auth ?? (custom ? 'custom' : (chosen?.kind ?? 'none'))}
          onChange={(kind) => {
            if (kind === 'none') put();
            else if (kind === 'key' || kind === 'signed' || kind === 'bearer' || kind === 'encoded')
              put({ ...start[kind], enabled: true });
            else if (kind !== 'custom' && kind !== 'blocked') put(undefined, kind);
          }}
          options={[
            ...(inherited ? [['inherit', 'Inherit'] as const] : []),
            ['none', 'No auth'],
            ['bearer', 'Bearer token'],
            ...(headersOnly ? [] : (Object.entries(schemeLabels) as [ApiAuthScheme, string][])),
            ...(headersOnly || chosen?.kind === 'encoded'
              ? [['encoded', 'Basic (Base64)'] as const]
              : []),
            ['key', 'API key'],
            ['signed', 'Signed header'],
          ]}
        />
      </SettingRow>
      {chosen?.kind === 'key' && (
        <SettingRow
          title="Header name"
          htmlFor={`${id}header`}
          control={
            <NameField
              id={`${id}header`}
              value={chosen.row.key}
              clean={(text) => text.trim()}
              valid={isHeader}
              problem="Use a valid header name, such as X-API-Key."
              onChange={(key) => put({ ...chosen.row, key, description: KEY_NOTE })}
            />
          }
        />
      )}
      {chosen && (
        <SettingRow
          title="Variable name"
          description={chosen.kind === 'encoded' && 'Holds the Base64 value'}
          htmlFor={`${id}variable`}
          control={
            <NameField
              key={chosen.kind}
              id={`${id}variable`}
              value={chosen.variable}
              clean={bare}
              valid={isVariable}
              problem="Use a variable name up to 32 characters, starting with a letter or underscore."
              onChange={(name) =>
                put({
                  ...chosen.row,
                  value: `${chosen.kind === 'key' || chosen.kind === 'signed' ? '' : chosen.kind === 'encoded' ? 'Basic ' : 'Bearer '}{{${name}}}`,
                })
              }
            />
          }
        />
      )}
    </SettingSection>
  );
}
