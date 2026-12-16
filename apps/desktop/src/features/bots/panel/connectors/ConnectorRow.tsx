import { ChevronDown, ChevronRight, CircleCheck, TriangleAlert } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';

function ConnectorIcon({ of }: { of: keyof typeof SOURCE_MARKS }) {
  const { icon: Icon, tint } = SOURCE_MARKS[of];
  return <Icon aria-hidden className={`size-4 shrink-0 ${tint}`} />;
}

/** What is wrong with a connector, in a few words. */
export function Warned({ children }: { children: ReactNode }) {
  return (
    <span className="flex items-center gap-1 text-state-waiting text-xs">
      <TriangleAlert aria-hidden className="size-3.5 shrink-0" /> {children}
    </span>
  );
}

export function Connected() {
  return (
    <span className="flex items-center gap-1 text-state-idle text-xs">
      <CircleCheck aria-hidden className="size-3.5" /> Connected
    </span>
  );
}

/** A connector as a row with its switch or button, which unfolds to `children`. */
export function ConnectorRow(props: {
  icon: keyof typeof SOURCE_MARKS;
  name: string;
  status: ReactNode;
  /** Before the control, quiet. */
  aside?: string;
  control: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <li data-testid="connector-row">
      <div className="relative flex min-h-12 items-center gap-2.5 px-3 hover:bg-accent/40">
        <ConnectorIcon of={props.icon} />
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2.5 py-2 text-left text-sm outline-none after:absolute after:inset-0 focus-visible:after:ring-[3px] focus-visible:after:ring-ring/50 focus-visible:after:ring-inset"
          onClick={() => setOpen(!open)}
        >
          <span className="font-medium">{props.name}</span>
          {props.status}
          <span className="ml-auto text-muted-foreground text-xs">{props.aside}</span>
        </button>
        <span className="z-10 flex">{props.control}</span>
        <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      </div>
      {open && (
        <div id={id} className="space-y-3 px-3 pt-1 pb-3.5 pl-[38px]">
          {props.children}
        </div>
      )}
    </li>
  );
}

/** A connector that cannot ask yet: why, and `children`, the step that puts it right. */
export function UnconnectedRow(props: {
  icon: keyof typeof SOURCE_MARKS;
  name: string;
  status: ReactNode;
  children: ReactNode;
}) {
  return (
    <li data-testid="connector-row" className="flex min-h-12 items-center gap-2.5 px-3 py-2">
      <ConnectorIcon of={props.icon} />
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2.5">
        <span className="font-medium text-sm">{props.name}</span>
        <span className="text-muted-foreground text-xs">{props.status}</span>
      </div>
      {props.children}
    </li>
  );
}
