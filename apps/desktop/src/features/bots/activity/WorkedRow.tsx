import { duration } from '@mesa/core/browser';
import { ChevronRight } from 'lucide-react';
import { type ReactNode, useState } from 'react';

/** A finished turn's work in one line, which opens to its steps and what was said between them. */
export function WorkedRow(props: { seconds: number; children: () => ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="text-[13px] text-muted-foreground">
      <button
        type="button"
        aria-expanded={open}
        className="-mx-1.5 flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => setOpen(!open)}
      >
        Worked for {duration(Math.max(1, Math.round(props.seconds)))}
        <ChevronRight
          aria-hidden
          className={`size-3.5 transition-transform ${open ? 'rotate-90' : ''}`}
        />
      </button>
      {open && <ol className="mt-4 flex flex-col gap-5 border-l pl-4">{props.children()}</ol>}
    </li>
  );
}
