import type { ApiCheck, ApiOutcome } from '@mesa/core/browser';
import { CircleAlert, CircleCheck, CircleDashed, X } from 'lucide-react';
import { useId } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { NativeSelect } from '@/components/ui/native-select';
import { cn } from '@/lib/utils';
import { CheckFields } from './CheckFields';
import { checkOf, kinds, problemOf } from './check';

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
  change: (check: ApiCheck) => void;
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
      ) : result ? (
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
