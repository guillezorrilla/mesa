import type { ReactNode } from 'react';
import { usePlace } from './usePlace';

/** Turns the buttons and fields in it off together while the shown machine is away; what they show stays. */
export function LiveActions({ children }: { children: ReactNode }) {
  return (
    <fieldset disabled={!usePlace().live} className="contents">
      {children}
    </fieldset>
  );
}
