import { type ReactNode, useEffect, useRef } from 'react';
import { StepBar } from '@/components/steps/StepBar';
import { cn } from '@/lib/utils';

/**
 * One of the three steps of a move. The two before the copy are of one height, so the dialog does not
 * jump between them. A step that comes after another takes the focus itself, so a second Enter presses
 * nothing in it.
 */
export function MoveStep({ at, children }: { at: 1 | 2 | 3; children: ReactNode }) {
  const step = useRef<HTMLDivElement>(null);
  const last = useRef(1);
  useEffect(() => {
    if (last.current !== at) step.current?.focus();
    last.current = at;
  }, [at]);
  return (
    <div
      ref={step}
      tabIndex={-1}
      className={cn(
        'grid grid-cols-[minmax(0,1fr)] content-start gap-4 outline-none',
        at < 3 && 'min-h-72',
      )}
    >
      <StepBar at={at} of={3} />
      {children}
    </div>
  );
}
