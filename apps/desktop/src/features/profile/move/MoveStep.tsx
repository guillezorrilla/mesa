import { type ReactNode, useEffect, useRef } from 'react';
import { StepBar } from '@/components/steps/StepBar';

/**
 * One of the three steps of a move, no shorter than the others so that the dialog does not jump. A
 * step that comes after another takes the focus itself, so a second Enter presses nothing in it.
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
      className="grid min-h-72 grid-cols-[minmax(0,1fr)] content-start gap-4 outline-none"
    >
      <StepBar at={at} of={3} />
      {children}
    </div>
  );
}
