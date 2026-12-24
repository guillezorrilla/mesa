import type { ReactNode } from 'react';

/** A titled box of rows. */
export function MoveGroup(props: { title: string; children: ReactNode }) {
  return (
    <section aria-label={props.title} className="space-y-2">
      <h3 className="font-medium text-sm">{props.title}</h3>
      <div className="divide-y overflow-hidden rounded-lg border">{props.children}</div>
    </section>
  );
}
