import type { ApiPair } from '@mesa/core/browser';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { AuthRow } from './AuthFrame';
import { KEY_NOTE, namesAuthorization } from './send/authorization';
import type { Typed } from './send/useTypedAuth';
import { referenceIn } from './variables/scope';
import { VariableInput } from './variables/VariableInput';

export type HeaderKind = 'bearer' | 'encoded' | 'key' | 'signed';

export const startRow: Record<HeaderKind, ApiPair> = {
  signed: {
    key: 'Authorization',
    value: '{{signedHeader}}',
    description: 'Signed authorization',
    enabled: true,
  },
  bearer: { key: 'Authorization', value: 'Bearer {{token}}', description: '', enabled: true },
  encoded: { key: 'Authorization', value: 'Basic {{basicAuth}}', description: '', enabled: true },
  key: { key: 'X-API-Key', value: '{{apiKey}}', description: KEY_NOTE, enabled: true },
};
const valueLabels: Record<HeaderKind, [label: string, placeholder: string]> = {
  bearer: ['Token', 'Token'],
  encoded: ['Credentials', 'username:password as Base64'],
  key: ['Value', 'Value'],
  signed: ['Header value', 'The whole value, with its scheme'],
};

/** A row saved as `{{name}}` after its scheme, or nothing for one written by hand. */
export function readRow(row: ApiPair) {
  const match = /^(?:(bearer|basic)\s+)?\{\{\s*([^{}\s][^{}]*)\}\}$/i.exec(row.value.trim());
  if (!match?.[2] || (match[1] && !namesAuthorization(row))) return;
  const scheme = match[1]?.toLowerCase();
  const kind: HeaderKind =
    row.description === 'Signed authorization'
      ? 'signed'
      : scheme === 'basic'
        ? 'encoded'
        : scheme === 'bearer'
          ? scheme
          : 'key';
  return { row, kind, variable: match[2].trim() };
}

const bare = (text: string) => text.trim().replace(/^\{\{\s*|\s*\}\}$/g, '');
// shortcut: the length limit stops most pasted secrets, not a short password; pick from the
// defined variables when one is saved by mistake.
const isVariable = (name: string) => /^[A-Za-z_][\w.-]{0,31}$/.test(name);
const isHeader = (name: string) =>
  /^[!#$%&'*+.^_`|~\w-]+$/.test(name) && !/^(host|content-length|transfer-encoding)$/i.test(name);

const isParam = (name: string) => /^[\w.[\]-]{1,64}$/.test(name);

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
    <div className="space-y-1">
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

/** A token or key: a value kept for this Mac, or a variable the request is saved with. */
export function HeaderFields({
  id,
  chosen,
  query,
  typed,
  put,
}: {
  id: string;
  chosen: NonNullable<ReturnType<typeof readRow>>;
  query?: boolean;
  typed?: Typed;
  /** Absent for a parent's rule, which is changed there. */
  put?: (row: ApiPair) => void;
}) {
  const { row, kind, variable } = chosen;
  const [label, placeholder] = valueLabels[kind];
  const prefix = { bearer: 'Bearer ', encoded: 'Basic ', key: '', signed: '' }[kind];
  const name = put && !typed && (
    <>
      <AuthRow title="Variable name" htmlFor={`${id}variable`}>
        <NameField
          key={kind}
          id={`${id}variable`}
          value={variable}
          clean={bare}
          valid={isVariable}
          problem="Use a variable name up to 32 characters, starting with a letter or underscore."
          onChange={(next) => put({ ...row, value: `${prefix}{{${next}}}` })}
        />
      </AuthRow>
      <Muted size="xs">Requests that use this are saved with {`{{${variable}}}`}.</Muted>
    </>
  );
  return (
    <>
      {kind === 'key' && put && (
        <AuthRow title="Key" htmlFor={`${id}header`}>
          <NameField
            id={`${id}header`}
            value={row.key}
            clean={(text) => text.trim()}
            valid={query ? isParam : isHeader}
            problem={
              query
                ? 'Use a parameter name, such as api_key.'
                : 'Use a valid header name, such as X-API-Key.'
            }
            onChange={(key) => put({ ...row, key, description: KEY_NOTE })}
          />
        </AuthRow>
      )}
      {name}
      {typed && (
        <AuthRow title={label} htmlFor={`${id}value`}>
          <VariableInput
            id={`${id}value`}
            size="sm"
            secret
            placeholder={placeholder}
            value={typed.values[variable] ?? ''}
            onChange={(event) => {
              const text = event.target.value;
              // A variable named here is part of the request, as if written in Headers.
              const named = put ? referenceIn(text) : undefined;
              if (put && named && named !== variable)
                put({ ...row, value: `${prefix}{{${named}}}` });
              typed.setValue(named ?? variable, text, variable);
            }}
          />
        </AuthRow>
      )}
    </>
  );
}
