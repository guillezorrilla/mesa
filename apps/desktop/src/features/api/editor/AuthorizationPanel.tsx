import type { ApiPair } from '@mesa/core/browser';
import { useId, useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';

type Kind = 'none' | 'bearer' | 'basic' | 'key';

// Keep recognizing a custom API key header after the user renames X-API-Key.
const KEY_NOTE = 'API key authorization';
const start: Record<Exclude<Kind, 'none'>, Pick<ApiPair, 'key' | 'value' | 'description'>> = {
  bearer: { key: 'Authorization', value: 'Bearer {{token}}', description: '' },
  basic: { key: 'Authorization', value: 'Basic {{basicAuth}}', description: '' },
  key: { key: 'X-API-Key', value: '{{apiKey}}', description: KEY_NOTE },
};
const guides = {
  bearer: 'the token alone, without the word Bearer',
  basic: 'username:password already encoded as Base64, without the word Basic',
  key: 'the API key',
};

const namesAuthorization = (row: ApiPair) => row.key.trim().toLowerCase() === 'authorization';
const isAuth = (row: ApiPair) =>
  row.enabled &&
  (namesAuthorization(row) ||
    row.key.trim().toLowerCase() === 'x-api-key' ||
    row.description === KEY_NOTE);

function read(row: ApiPair) {
  const match = /^(?:(bearer|basic)\s+)?\{\{\s*([^{}\s][^{}]*)\}\}$/i.exec(row.value.trim());
  if (!match?.[2] || (match[1] && !namesAuthorization(row))) return;
  const scheme = match[1]?.toLowerCase();
  const kind = scheme === 'bearer' || scheme === 'basic' ? scheme : 'key';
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
        className="font-mono"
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
  onChange,
}: {
  headers: ApiPair[];
  onChange: (headers: ApiPair[]) => void;
}) {
  const id = useId();
  const rows = headers.filter(isAuth);
  const auth = rows.length === 1 && rows[0] ? read(rows[0]) : undefined;
  const custom = rows.length > 0 && !auth;

  function put(next?: ApiPair) {
    const others = headers.filter((row) => !isAuth(row));
    const at = headers.findIndex(isAuth);
    if (next) others.splice(at < 0 ? others.length : at, 0, next);
    onChange(others);
  }

  return (
    <SettingSection
      id={id}
      title="Authorization"
      description="Sent as a request header. Other headers stay as they are."
      note={
        auth && (
          <>
            Enter <code className="font-mono text-foreground">{auth.variable}</code> when prompted.
            Use {guides[auth.kind]}. The request saves only the variable's name, never its value.
          </>
        )
      }
    >
      <SettingRow
        title="Type"
        description={
          custom &&
          'Custom authorization. Edit it in Headers or choose a type to replace all authorization headers.'
        }
      >
        <SegmentedControl<Kind | 'custom'>
          label="Authorization type"
          className="w-fit max-w-full flex-wrap"
          value={custom ? 'custom' : (auth?.kind ?? 'none')}
          onChange={(kind) => {
            if (kind === 'none') put();
            else if (kind !== 'custom') put({ ...start[kind], enabled: true });
          }}
          options={[
            ['none', 'No auth'],
            ['bearer', 'Bearer token'],
            ['basic', 'Basic'],
            ['key', 'API key'],
          ]}
        />
      </SettingRow>
      {auth?.kind === 'key' && (
        <SettingRow
          title="Header name"
          htmlFor={`${id}header`}
          control={
            <NameField
              id={`${id}header`}
              value={auth.row.key}
              clean={(text) => text.trim()}
              valid={isHeader}
              problem="Use a valid header name, such as X-API-Key."
              onChange={(key) => put({ ...auth.row, key, description: KEY_NOTE })}
            />
          }
        />
      )}
      {auth && (
        <SettingRow
          title="Variable name"
          description={auth.kind === 'basic' && 'Holds the Base64 value'}
          htmlFor={`${id}variable`}
          control={
            <NameField
              key={auth.kind}
              id={`${id}variable`}
              value={auth.variable}
              clean={bare}
              valid={isVariable}
              problem="Use a variable name up to 32 characters, starting with a letter or underscore."
              onChange={(name) =>
                put({
                  ...auth.row,
                  value: `${auth.kind === 'key' ? '' : auth.kind === 'basic' ? 'Basic ' : 'Bearer '}{{${name}}}`,
                })
              }
            />
          }
        />
      )}
    </SettingSection>
  );
}
