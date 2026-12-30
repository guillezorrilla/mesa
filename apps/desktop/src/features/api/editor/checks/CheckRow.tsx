import type { ApiCheck, ApiJsonType, ApiOutcome } from '@mesa/core/browser';
import { CircleAlert, CircleCheck, CircleDashed, X } from 'lucide-react';
import { useId } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { cn } from '@/lib/utils';
import { checkOf, jsonTypes, kinds, problemOf } from './check';

type Fields = { check: ApiCheck; n: number; invalid: boolean; note: string; change: Change };
type Change = (check: ApiCheck) => void;

export function CheckRow({
  check,
  n,
  outcome,
  change,
  remove,
}: {
  check: ApiCheck;
  n: number;
  outcome?: ApiOutcome;
  change: Change;
  remove: () => void;
}) {
  const note = useId();
  const problem = problemOf(check);
  const result = problem ? undefined : outcome;
  const [Icon, state, tone] = !result
    ? ([CircleDashed, 'Not run', 'text-muted-foreground'] as const)
    : result.passed
      ? ([CircleCheck, 'Passed', 'text-state-idle'] as const)
      : ([CircleAlert, 'Failed', 'text-state-failed'] as const);
  return (
    <li className="space-y-2 px-3 py-2">
      <div className="flex flex-wrap items-center gap-2">
        <span className={cn('flex w-20 shrink-0 items-center gap-1.5 text-xs', tone)}>
          <Icon aria-hidden className="size-3.5" />
          {state}
        </span>
        <div className="w-48 shrink-0">
          <NativeSelect
            size="sm"
            aria-label={`Test ${n}`}
            value={check.kind}
            onChange={(e) => change(checkOf(e.target.value as ApiCheck['kind'], check))}
          >
            {Object.entries(kinds).map(([kind, label]) => (
              <option key={kind} value={kind}>
                {label}
              </option>
            ))}
          </NativeSelect>
        </div>
        <div className="flex min-w-48 flex-1 gap-2">
          <CheckFields check={check} n={n} invalid={!!problem} note={note} change={change} />
        </div>
        <IconButton icon={X} label={`Remove test ${n}`} onClick={remove} />
      </div>
      {problem ? (
        <ErrorLine id={note} className="text-xs">
          {problem}
        </ErrorLine>
      ) : result && !result.passed ? (
        <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 rounded-md bg-panel px-3 py-2 text-xs">
          <dt className="text-muted-foreground">Expected</dt>
          <dd className="select-text font-mono [overflow-wrap:anywhere]">{result.expected}</dd>
          <dt className="text-muted-foreground">Actual</dt>
          <dd className="select-text font-mono [overflow-wrap:anywhere]">{result.actual}</dd>
        </dl>
      ) : null}
    </li>
  );
}

function CheckFields({ check, n, invalid, note, change }: Fields) {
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
        change(
          kind === 'jsonType'
            ? { kind, value: { ...value, pointer: next } }
            : { kind, value: { ...value, pointer: next } },
        );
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
          value={value.equals}
          onChange={(e) => change({ kind, value: { ...value, equals: e.target.value } })}
        />
      )}
    </>
  );
}
