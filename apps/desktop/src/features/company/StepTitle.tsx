import { type ReactNode, useEffect, useRef } from 'react';

/** The question of a step. It takes the focus as the step opens, so a screen reader starts there. */
export function StepTitle({ children }: { children: ReactNode }) {
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus(), []);
  return (
    <h3 ref={title} tabIndex={-1} className="font-semibold text-base outline-none">
      {children}
    </h3>
  );
}
