import type { ReactNode } from 'react';
import { type FileAt, useBlame } from './useBlame';

/** Its children once a commit is known to hold the file: one outside Git, or new, has no history. */
export function WhenCommitted({ children, ...file }: FileAt & { children: ReactNode }) {
  return useBlame(file).data && children;
}
