import { duration } from '@mesa/core/browser';
import { ChevronRight } from 'lucide-react';
import { type ReactNode, use, useEffectEvent, useLayoutEffect } from 'react';
import { ChatReading, useRowChoice } from '@/features/sessions/chat/reading/reading';

/** A finished turn's work in one line, which opens to its steps and what was said between them. */
export function WorkedRow(props: {
  id: string;
  reveal: boolean;
  seconds: number;
  children: () => ReactNode;
}) {
  const { settings } = use(ChatReading);
  const [open, setOpen] = useRowChoice(props.id, settings.steps || settings.thinking);
  const reveal = useEffectEvent(() => setOpen(true));
  useLayoutEffect(() => {
    if (props.reveal) reveal();
  }, [props.reveal]);
  const expanded = open || props.reveal;
  return (
    <li className="border-b pb-2.5 text-[15px] text-muted-foreground">
      <button
        type="button"
        aria-expanded={expanded}
        className="-mx-1.5 flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => setOpen(!open)}
      >
        Worked for {duration(Math.max(1, Math.round(props.seconds)))}
        <ChevronRight
          aria-hidden
          className={`size-3.5 transition-transform ${expanded ? 'rotate-90' : ''}`}
        />
      </button>
      {expanded && (
        <ol className="mt-4 flex flex-col gap-5 border-l pb-2 pl-4">{props.children()}</ol>
      )}
    </li>
  );
}
