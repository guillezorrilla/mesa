import type { ApiAuthScheme } from '@mesa/core/browser';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { AuthRow } from './AuthFrame';
import { SecretInput } from './SecretInput';
import { type CredentialField, type Credentials, shownFields } from './send/schemes';

/** What one scheme signs with, its rarer options folded. */
export function CredentialFields({
  scheme,
  credentials,
  change,
  idPrefix = 'credential-',
}: {
  scheme: ApiAuthScheme;
  credentials: Credentials;
  change: (value: Credentials) => void;
  idPrefix?: string;
}) {
  const fields = shownFields(scheme, credentials);
  const row = (field: CredentialField) => (
    <AuthRow key={field.key} title={field.label} htmlFor={idPrefix + field.key}>
      <CredentialInput
        id={idPrefix + field.key}
        field={field}
        value={credentials[field.key]}
        change={(value) => change({ ...credentials, [field.key]: value })}
      />
    </AuthRow>
  );
  const advanced = fields.filter((field) => field.advanced);
  return (
    <>
      {fields.filter((field) => !field.advanced).map(row)}
      {advanced.length > 0 && (
        <FoldGroup name="Advanced configuration" folded>
          <div className="grid gap-4 pt-2">{advanced.map(row)}</div>
        </FoldGroup>
      )}
    </>
  );
}

function CredentialInput({
  id,
  field: { kind, options = [], placeholder, optional, blank, label },
  value,
  change,
}: {
  id: string;
  field: CredentialField;
  value: Credentials[string];
  change: (value: Credentials[string]) => void;
}) {
  const typed = (text: string) => change(optional && !blank && !text ? undefined : text);
  const common = {
    id,
    size: 'sm',
    placeholder: placeholder ?? label,
    required: !optional,
    value: `${value ?? ''}`,
    onChange: (event: { target: { value: string } }) => typed(event.target.value),
  } as const;
  switch (kind) {
    case 'check':
      return (
        <Checkbox
          id={id}
          className="mt-2"
          checked={!!value}
          onCheckedChange={(on) => change(on === true || undefined)}
        />
      );
    case 'select':
      return (
        <NativeSelect
          id={id}
          size="sm"
          value={`${value ?? options[0]}`}
          onChange={(event) => change(event.target.value)}
        >
          {options.map((option) => (
            <option key={option} value={option}>
              {option}
            </option>
          ))}
        </NativeSelect>
      );
    case 'json': {
      const { size: _, ...rest } = common;
      return <Textarea {...rest} rows={4} spellCheck={false} className="font-mono text-xs" />;
    }
    case 'number':
      return (
        <Input
          {...common}
          type="number"
          min={1}
          onChange={(event) =>
            change(event.target.value ? Math.trunc(Number(event.target.value)) : undefined)
          }
        />
      );
    case 'text':
      return (
        <Input
          {...common}
          autoComplete="off"
          spellCheck={false}
          className="focus-visible:transition-none"
        />
      );
    default:
      return <SecretInput {...common} />;
  }
}
