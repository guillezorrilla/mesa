import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';

/** One line of a list in the guide: a thing, a word on it, and what can be done with it. */
export function GuideRow(props: {
  title: string;
  line?: ReactNode;
  /** In a narrow column: what can be done goes below a long name. */
  wraps?: boolean;
  children?: ReactNode;
}) {
  return (
    <li
      className={cn(
        'flex min-h-12 items-center gap-x-3 gap-y-2 border-b py-2 text-sm last:border-b-0',
        props.wraps && 'flex-wrap',
      )}
    >
      <div className={cn('min-w-0 break-words', props.wraps ? 'max-w-full flex-auto' : 'flex-1')}>
        <p className="font-medium">{props.title}</p>
        {props.line && <Muted>{props.line}</Muted>}
      </div>
      {props.children}
    </li>
  );
}
