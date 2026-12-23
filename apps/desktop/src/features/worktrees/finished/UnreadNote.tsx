import { CircleHelp } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';

/** What a scan could not read, and so left out. */
export function UnreadNote(props: { children: ReactNode }) {
  return (
    <Muted size="xs" className="flex items-center gap-1.5">
      <CircleHelp aria-hidden className="size-3.5 shrink-0" />
      {props.children}
    </Muted>
  );
}
