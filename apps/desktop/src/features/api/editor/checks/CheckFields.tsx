import type { ApiCheck, ApiJsonType, ApiRelation } from '@mesa/core/browser';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { checkOf, denied, jsonTypes, kinds, relations } from './check';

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
  const pattern = (kind === 'jsonMatches' || kind === 'headerMatches') && (
    <>
      <Input
        {...field}
        className="font-mono"
        aria-label={`Pattern ${n}`}
        placeholder="^[a-z]+$"
        value={value.pattern}
        onChange={(e) => change({ kind, value: { ...value, pattern: e.target.value } } as ApiCheck)}
      />
      <Label className="shrink-0 text-xs">
        <Checkbox
          checked={value.ignoreCase === true}
          onCheckedChange={(on) =>
            change({ kind, value: { ...value, ignoreCase: on === true } } as ApiCheck)
          }
        />
        Ignore case
      </Label>
    </>
  );
  if (kind === 'headerMatches')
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
        {pattern}
      </>
    );
  if (kind === 'header' || kind === 'headerContains')
    return (
      <>
        <Input
          {...field}
          className="font-mono"
          aria-label={`Header name ${n}`}
          placeholder="content-type"
          value={value.name}
          onChange={(e) => change({ kind, value: { ...value, name: e.target.value } } as ApiCheck)}
        />
        <Input
          size="sm"
          className="font-mono"
          aria-label={`Expected value ${n}`}
          placeholder={kind === 'header' ? 'Any value' : 'application/json'}
          value={kind === 'header' ? value.equals : value.contains}
          onChange={(e) =>
            change(
              kind === 'header'
                ? { kind, value: { ...value, equals: e.target.value } }
                : { kind, value: { ...value, contains: e.target.value } },
            )
          }
        />
      </>
    );
  if (kind === 'not')
    return (
      <>
        <NativeSelect
          size="sm"
          aria-label={`Check to turn around ${n}`}
          value={value.kind}
          onChange={(e) =>
            change({ kind, value: checkOf(e.target.value as ApiCheck['kind'], value) })
          }
        >
          {Object.entries(kinds)
            .filter(([inner]) => denied(inner as ApiCheck['kind']))
            .map(([inner, label]) => (
              <option key={inner} value={inner}>
                {label}
              </option>
            ))}
        </NativeSelect>
        <CheckFields
          check={value}
          n={n}
          invalid={invalid}
          note={note}
          change={(inner) => change({ kind, value: inner })}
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
        else if (kind === 'jsonCompare') change({ kind, value: { ...value, pointer: next } });
        else if (kind === 'jsonMatches') change({ kind, value: { ...value, pointer: next } });
        else if (kind === 'jsonSchema') change({ kind, value: { ...value, pointer: next } });
        else change({ kind, value: { ...value, pointer: next } });
      }}
    />
  );
  if (kind === 'jsonMatches')
    return (
      <>
        {pointer}
        {pattern}
      </>
    );
  if (kind === 'jsonSchema')
    return (
      <>
        {pointer}
        <Textarea
          aria-label={`Schema ${n}`}
          aria-invalid={invalid}
          aria-describedby={invalid ? note : undefined}
          className="max-h-40 font-mono text-xs"
          value={value.schema}
          onChange={(e) => change({ kind, value: { ...value, schema: e.target.value } })}
        />
      </>
    );
  if (kind === 'jsonCompare')
    return (
      <>
        {pointer}
        <NativeSelect
          size="sm"
          aria-label={`Compared value ${n}`}
          value={value.length ? 'length' : 'value'}
          onChange={(e) =>
            change({ kind, value: { ...value, length: e.target.value === 'length' } })
          }
        >
          <option value="value">Value</option>
          <option value="length">Length</option>
        </NativeSelect>
        <NativeSelect
          size="sm"
          aria-label={`Comparison ${n}`}
          value={value.relation}
          onChange={(e) =>
            change({ kind, value: { ...value, relation: e.target.value as ApiRelation } })
          }
        >
          {Object.entries(relations).map(([relation, label]) => (
            <option key={relation} value={relation}>
              {label}
            </option>
          ))}
        </NativeSelect>
        <Input
          {...field}
          type="number"
          step="any"
          aria-label={`Expected value ${n}`}
          value={Number.isFinite(value.than) ? value.than : ''}
          onChange={(e) =>
            change({ kind, value: { ...value, than: Number.parseFloat(e.target.value) } })
          }
        />
      </>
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
