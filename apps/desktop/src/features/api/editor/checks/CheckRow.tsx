import type { ApiCheck, ApiOutcome } from '@mesa/core/browser';
import { CircleCheck, CircleDashed, CircleX, Pencil, Trash2 } from 'lucide-react';
import { useId, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { cn } from '@/lib/utils';
import { CheckEditor } from './CheckEditor';
import { problemOf, wordsOf } from './check';

/** One check on a line, with what the response gave. Its pencil opens the fields under it. */
export function CheckRow({
  check,
  n,
  outcome,
  editing,
  edit,
  change,
  remove,
}: {
  check: ApiCheck;
  n: number;
  outcome?: ApiOutcome;
  editing: boolean;
  edit: (on: boolean) => void;
  change: (check: ApiCheck) => void;
  remove: () => void;
}) {
  const note = useId();
  const pencil = useRef<HTMLButtonElement>(null);
  const problem = problemOf(check);
  const result = problem ? undefined : outcome;
  const [subject, relation, expected] = wordsOf(check);
  const [Icon, state, tone] = !result
    ? ([CircleDashed, 'Not run', 'text-muted-foreground'] as const)
    : result.passed
      ? ([CircleCheck, 'Passed', 'text-state-idle'] as const)
      : ([CircleX, 'Failed', 'text-state-failed'] as const);
  return (
    <li className="px-3 py-1">
      <div className="flex min-h-8 items-center gap-3">
        <span title={state} className={cn('shrink-0', tone)}>
          <Icon aria-hidden className="size-4" />
          <span className="sr-only">{state} </span>
        </span>
        <div className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-2 [overflow-wrap:anywhere] @xl:grid @xl:grid-cols-[minmax(0,3fr)_5rem_minmax(0,3fr)_minmax(0,3fr)] @xl:gap-x-3">
          <span>{subject} </span>
          <span className="text-muted-foreground">{relation} </span>
          <span className="line-clamp-2 select-text font-mono text-state-working text-xs">
            {expected}{' '}
          </span>
          <span className={cn('text-xs max-@xl:basis-full', tone)}>
            {result ? (
              <>
                Received <span className="select-text font-mono">{result.actual}</span>
              </>
            ) : (
              <span aria-hidden>{state}</span>
            )}
          </span>
        </div>
        <div className="flex shrink-0">
          <IconButton
            ref={pencil}
            icon={Pencil}
            label={`Edit check ${n}`}
            aria-expanded={editing}
            onClick={() => edit(!editing)}
          />
          <IconButton icon={Trash2} label={`Remove check ${n}`} onClick={remove} />
        </div>
      </div>
      {editing && (
        <CheckEditor
          check={check}
          n={n}
          invalid={!!problem}
          note={note}
          change={change}
          done={() => {
            edit(false);
            pencil.current?.focus();
          }}
        />
      )}
      {problem && (
        <ErrorLine id={note} className="pb-1 pl-7 text-xs">
          {problem}
        </ErrorLine>
      )}
    </li>
  );
}
