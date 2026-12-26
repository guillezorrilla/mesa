import type { KeyboardEvent, ReactNode } from 'react';
import { cn } from '@/lib/utils';

/**
 * The root of one side panel's content, filling the pane under its header. It can hold the
 * keyboard itself, so the pane's focus key lands where the panel's own keys work.
 */
export function PanelBody(props: {
  label: string;
  className?: string;
  onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void;
  children: ReactNode;
}) {
  return (
    <section
      data-panel-body
      aria-label={props.label}
      tabIndex={-1}
      onKeyDown={props.onKeyDown}
      className={cn('flex min-h-0 min-w-0 flex-1 flex-col outline-none', props.className)}
    >
      {props.children}
    </section>
  );
}
