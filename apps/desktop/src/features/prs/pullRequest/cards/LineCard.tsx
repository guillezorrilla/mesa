import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** The card of what is said on lines: a head that says what it is and where, and its content. */
export function LineCard(props: {
  /** Names it for readers. */
  label: string;
  /** The one last gone to. */
  selected?: boolean;
  head: ReactNode;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <article
      aria-label={props.label}
      aria-current={props.selected || undefined}
      className={cn(
        'my-3 max-w-3xl rounded-lg border bg-card font-sans shadow-sm',
        props.className,
        props.selected && 'border-ring border-solid ring-1 ring-ring',
      )}
    >
      <header className="flex min-h-11 flex-wrap items-center gap-x-2 rounded-t-[inherit] bg-foreground/3 py-1 pr-1.5 pl-3.5 text-[13px] not-last:border-b">
        {props.head}
      </header>
      {props.children && (
        <div className="grid grid-cols-[minmax(0,1fr)] gap-4 p-3.5">{props.children}</div>
      )}
    </article>
  );
}
