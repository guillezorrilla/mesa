import { type ReactNode, useEffect, useRef } from 'react';
import { cn } from '@/lib/utils';
import { StepSection } from './StepSection';

export type StepPart = {
  id: string;
  title: string;
  line?: string | undefined;
  done: boolean;
  /** Whether a press opens it now. */
  opens: boolean;
  body: ReactNode;
};

/**
 * The parts of a setup under each other, with the one at `at` open. What was typed in another stays
 * in it. A part that opens takes the focus, so a second Enter presses nothing in it.
 */
export function StepStack(props: {
  parts: readonly StepPart[];
  at: number;
  onOpen: (index: number) => void;
  /** Changes as the open part shows something else, which takes the focus too. */
  view?: string | number;
  className?: string;
}) {
  const { parts, at } = props;
  const open = useRef<HTMLDivElement>(null);
  const now = `${parts[at]?.id} ${props.view ?? ''}`;
  const before = useRef(now);
  useEffect(() => {
    if (before.current === now) return;
    before.current = now;
    open.current?.focus({ preventScroll: true });
    open.current?.closest('li')?.scrollIntoView({ block: 'nearest' });
  }, [now]);
  return (
    <ol className={cn('grid grid-cols-[minmax(0,1fr)] content-start gap-2', props.className)}>
      {parts.map((part, index) => (
        <StepSection
          key={part.id}
          n={index + 1}
          title={part.title}
          line={part.line}
          done={part.done}
          open={index === at}
          onToggle={part.opens && index !== at ? () => props.onOpen(index) : undefined}
        >
          <div
            ref={index === at ? open : undefined}
            data-step={part.id}
            tabIndex={-1}
            className="grid grid-cols-[minmax(0,1fr)] content-start gap-4 outline-none"
          >
            {part.body}
          </div>
        </StepSection>
      ))}
    </ol>
  );
}
