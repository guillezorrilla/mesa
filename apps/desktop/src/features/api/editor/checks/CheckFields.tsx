import type { ApiCheck, ApiJsonType } from '@mesa/core/browser';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { jsonTypes } from './check';

/** What one test expects. `n` tells its fields from those of the other tests. */
export function CheckFields({
  check,
  n,
  invalid,
  note,
  change,
}: {
  check: ApiCheck;
  n: number | string;
  invalid: boolean;
  note: string;
  change: (check: ApiCheck) => void;
}) {
  const { kind, value } = check;
  const field = {
    size: 'sm',
    'aria-invalid': invalid,
    'aria-describedby': invalid ? note : undefined,
  } as const;
  if (kind === 'status' || kind === 'withinMs')
    return (
      <Input
        {...field}
        type="number"
        aria-label={`Expected value ${n}`}
        value={value || ''}
        onChange={(e) => change({ kind, value: Number(e.target.value) })}
      />
    );
  if (kind === 'statusIn' || kind === 'bodyContains')
    return (
      <Input
        {...field}
        className="font-mono"
        aria-label={`Expected value ${n}`}
        placeholder={kind === 'statusIn' ? '200, 201 or 2xx' : 'Text in the body'}
        value={value}
        onChange={(e) => change({ kind, value: e.target.value })}
      />
    );
  if (kind === 'jsonPointer')
    return (
      <Input
        {...field}
        className="font-mono"
        aria-label={`JSON path ${n}`}
        placeholder="/items/0/id"
        value={value}
        onChange={(e) => change({ kind, value: e.target.value })}
      />
    );
  if (kind === 'header')
    return (
      <>
        <Input
          {...field}
          className="font-mono"
          aria-label={`Header name ${n}`}
          placeholder="content-type"
          value={value.name}
          onChange={(e) => change({ kind, value: { ...value, name: e.target.value } })}
        />
        <Input
          size="sm"
          className="font-mono"
          aria-label={`Expected value ${n}`}
          placeholder="Any value"
          value={value.equals}
          onChange={(e) => change({ kind, value: { ...value, equals: e.target.value } })}
        />
      </>
    );
  const pointer = (
    <Input
      {...field}
      className="font-mono"
      aria-label={`JSON path ${n}`}
      placeholder="Whole body"
      value={value.pointer}
      onChange={(e) => {
        const next = e.target.value;
        if (kind === 'jsonType') change({ kind, value: { ...value, pointer: next } });
        else if (kind === 'jsonEquals') change({ kind, value: { ...value, pointer: next } });
        else change({ kind, value: { ...value, pointer: next } });
      }}
    />
  );
  return (
    <>
      {pointer}
      {kind === 'jsonType' ? (
        <NativeSelect
          size="sm"
          aria-label={`Expected type ${n}`}
          value={value.type}
          onChange={(e) =>
            change({ kind, value: { ...value, type: e.target.value as ApiJsonType } })
          }
        >
          {jsonTypes.map((type) => (
            <option key={type}>{type}</option>
          ))}
        </NativeSelect>
      ) : (
        <Input
          {...field}
          className="font-mono"
          aria-label={`Expected value ${n}`}
          placeholder={'42, true or "open"'}
          value={kind === 'jsonEquals' ? value.equals : value.contains}
          onChange={(e) =>
            change(
              kind === 'jsonEquals'
                ? { kind, value: { ...value, equals: e.target.value } }
                : { kind, value: { ...value, contains: e.target.value } },
            )
          }
        />
      )}
    </>
  );
}
