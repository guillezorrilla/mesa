import type { ReactNode } from 'react';

/**
 * One thing said in a conversation: a face, who and when beside it, and the words under that. In a
 * `group/said` item a thin line leads from its face to the next one's.
 */
export function Entry(props: { face: ReactNode; head: ReactNode; children?: ReactNode }) {
  return (
    <div className="relative grid grid-cols-[1.75rem_minmax(0,1fr)] gap-x-3">
      {props.face}
      <span
        aria-hidden
        className="absolute top-9 -bottom-3 left-3.5 w-px bg-border group-last/said:hidden"
      />
      <div className="min-w-0">
        <div className="flex min-h-7 flex-wrap items-center gap-x-2 text-sm">{props.head}</div>
        {props.children}
      </div>
    </div>
  );
}
