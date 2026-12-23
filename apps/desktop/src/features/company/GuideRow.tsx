import type { ReactNode } from 'react';
import { Muted } from '@/components/Muted';

/** One line of a list in the guide: a thing, a word on it, and what can be done with it. */
export function GuideRow(props: { title: string; line?: ReactNode; children?: ReactNode }) {
  return (
    <li className="flex min-h-12 items-center gap-3 border-b py-2 text-sm last:border-b-0">
      <div className="min-w-0 flex-1 break-words">
        <p className="font-medium">{props.title}</p>
        {props.line && <Muted>{props.line}</Muted>}
      </div>
      {props.children}
    </li>
  );
}
