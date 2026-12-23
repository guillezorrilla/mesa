import { ChevronDown, ChevronRight } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';

/** A named group whose header folds it and says how many it holds. */
export function FoldGroup(props: {
  name: string;
  count?: number;
  /** Folded at first. */
  folded?: boolean;
  className?: string;
  /** At the right of its header. */
  action?: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(!props.folded);
  const id = useId();
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <section aria-labelledby={id} data-group={props.name} className={props.className}>
      <div className="flex items-center justify-between">
        <h3 className="flex">
          <button
            id={id}
            type="button"
            aria-expanded={open}
            className="-mx-1.5 flex items-center gap-2.5 rounded-md px-1.5 py-1 font-medium text-[13px] text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            onClick={() => setOpen(!open)}
          >
            <Chevron aria-hidden className="mx-px size-3.5" />
            {props.name}
            {props.count !== undefined && (
              <span className="font-normal text-xs tabular-nums">{props.count}</span>
            )}
          </button>
        </h3>
        {props.action}
      </div>
      {open && <div className="mt-1">{props.children}</div>}
    </section>
  );
}
