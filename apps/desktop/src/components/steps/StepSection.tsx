import { ChevronDown } from 'lucide-react';
import { type ReactNode, useId, useRef } from 'react';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import { StepMark } from './StepMark';

/** One part of a setup in an `ol`: only the open one shows its line and what it holds. */
export function StepSection(props: {
  n: number;
  title: string;
  line?: string;
  done: boolean;
  /** At the end of its header, such as "Optional". */
  note?: string | undefined;
  open: boolean;
  /** Opens or folds it; none while it cannot be opened. */
  onToggle?: (() => void) | undefined;
  /** Folding it hides what it holds, so work under way there goes on. */
  keep?: boolean;
  children?: ReactNode;
}) {
  const id = useId();
  const { done, open, onToggle } = props;
  const opened = useRef(false);
  opened.current ||= open;
  return (
    <li className={cn('rounded-lg border', open && 'bg-card')} data-testid="step-section">
      <h3>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={open ? id : undefined}
          disabled={!onToggle}
          onClick={onToggle}
          className={cn(
            'flex w-full items-center gap-3 rounded-lg px-4 py-3 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
            onToggle && !open && 'hover:bg-accent',
          )}
        >
          <StepMark state={done ? 'done' : 'todo'} n={props.n} />
          <span
            className={cn(
              'min-w-0 flex-1 font-medium text-sm',
              !open && !done && 'text-muted-foreground',
            )}
          >
            {props.title}
            {done && <span className="sr-only">, done</span>}
          </span>
          {props.note && <span className="text-muted-foreground text-xs">{props.note}</span>}
          {onToggle && (
            <ChevronDown
              aria-hidden
              className={cn('size-4 shrink-0 text-muted-foreground', open && 'rotate-180')}
            />
          )}
        </button>
      </h3>
      {(open || (props.keep && opened.current)) && (
        <div id={id} hidden={!open} className="space-y-4 pr-4 pb-4 pl-12">
          {props.line && <Muted className="-mt-1">{props.line}</Muted>}
          {props.children}
        </div>
      )}
    </li>
  );
}
