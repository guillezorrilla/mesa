import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { RetryButton } from './RetryButton';

/** What went wrong (or, as a warning, soon will): what, why, and what to do about it. Every failed read uses it. */
export function Notice(props: {
  title: ReactNode;
  children?: ReactNode;
  tone?: 'failed' | 'warning';
  /** What mends it, at the end; Try again comes from `onRetry`. */
  action?: ReactNode;
  onRetry?: (() => unknown) | undefined;
  className?: string;
}) {
  const warning = props.tone === 'warning';
  return (
    <div
      role={warning ? 'status' : 'alert'}
      className={cn(
        'flex flex-wrap items-start gap-x-3 gap-y-2 rounded-lg border bg-card px-4 py-3 text-left font-sans text-sm',
        props.className,
      )}
    >
      <TriangleAlert
        aria-hidden
        className={cn(
          'mt-0.5 size-4 shrink-0',
          warning ? 'text-state-waiting' : 'text-state-failed',
        )}
      />
      <div className="grid min-w-0 flex-1 basis-40 gap-1">
        <p className="font-medium">{props.title}</p>
        {props.children && (
          <div className="grid min-w-0 gap-2 text-muted-foreground [overflow-wrap:anywhere]">
            {props.children}
          </div>
        )}
      </div>
      {(props.action || props.onRetry) && (
        <div className="ml-auto flex shrink-0 items-center gap-2">
          {props.action}
          {props.onRetry && <RetryButton onRetry={props.onRetry} />}
        </div>
      )}
    </div>
  );
}
