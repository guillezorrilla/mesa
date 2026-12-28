import type { ComponentProps, ReactNode } from 'react';
import { cn } from '@/lib/utils';

/**
 * A line of Home, the one shape all of its groups have: a mark, a number, a title, and a grey value
 * at the right edge. It is a button when it opens something.
 */
export function HomeRow({
  mark,
  number,
  title,
  note,
  quiet,
  children,
  className,
  ...props
}: {
  mark: ReactNode;
  number?: number;
  title: string;
  /** What goes on in it now, under its title. */
  note?: string;
  /** Over and done with: its title is grey. */
  quiet?: boolean;
  /** At the right edge. */
  children?: ReactNode;
} & Omit<ComponentProps<'button'>, 'title' | 'children'>) {
  const shape = cn(
    '-mx-1.5 flex min-h-8 w-[calc(100%+0.75rem)] min-w-0 items-center gap-2.5 rounded-md px-1.5 text-left text-sm [&>svg]:size-4 [&>svg]:shrink-0',
    props.onClick &&
      'hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2',
    className,
  );
  const inside = (
    <>
      {mark}
      <span className={cn('min-w-0 flex-1', note && 'py-1')}>
        <span className="flex min-w-0 gap-2">
          {number !== undefined && (
            <span className="shrink-0 text-muted-foreground tabular-nums">#{number}</span>
          )}
          <span className={cn('truncate', quiet && 'text-muted-foreground')}>{title}</span>
        </span>
        {note && <span className="block truncate text-muted-foreground text-xs">{note}</span>}
      </span>
      {children}
    </>
  );
  return props.onClick ? (
    <button type="button" title={title} className={shape} {...props}>
      {inside}
    </button>
  ) : (
    <div title={title} className={shape}>
      {inside}
    </div>
  );
}

/** The grey value at the right edge of a row. */
export const RowValue = ({ className, ...props }: ComponentProps<'span'>) => (
  <span
    className={cn('max-w-[55%] shrink-0 truncate text-muted-foreground text-xs', className)}
    {...props}
  />
);
