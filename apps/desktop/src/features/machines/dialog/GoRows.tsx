import { ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';

/** A titled box of rows that each lead on. */
export function GoRows({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="space-y-2">
      <h3 className="font-medium text-sm">{title}</h3>
      <div className="divide-y overflow-hidden rounded-lg border">{children}</div>
    </section>
  );
}

export function GoRow(props: {
  title: string;
  line?: string | undefined;
  disabled?: boolean;
  onGo: () => void;
}) {
  return (
    <button
      type="button"
      disabled={props.disabled}
      onClick={props.onGo}
      className="flex w-full items-center gap-3 px-4 py-3 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 disabled:opacity-60"
    >
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm">{props.title}</span>
        {props.line && <Muted size="xs">{props.line}</Muted>}
      </span>
      <ChevronRight aria-hidden className="size-4 shrink-0 text-muted-foreground" />
    </button>
  );
}
