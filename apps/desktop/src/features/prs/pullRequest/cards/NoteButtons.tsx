import type { ReactNode } from 'react';

/** The ways to act on a note, under its words. */
export const NoteButtons = (props: { children: ReactNode }) => (
  <div className="mt-3 flex flex-wrap items-center gap-2">{props.children}</div>
);
