import type { ReactNode } from 'react';

/** The list at a screen's left, on its own scroll, beside what is picked in it. */
export function ListPane(props: { label: string; children: ReactNode }) {
  return (
    <section
      aria-label={props.label}
      className="w-72 shrink-0 overflow-y-auto border-r p-3 [scrollbar-gutter:stable]"
    >
      {props.children}
    </section>
  );
}
