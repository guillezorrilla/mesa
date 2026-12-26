import type { ReactNode } from 'react';
import { Working } from '@/components/status/Working';

/** What is being read, in the middle of the space it fills. */
export const Middle = ({ children }: { children: ReactNode }) => (
  <div className="flex min-h-40 items-center justify-center">
    <Working>{children}</Working>
  </div>
);
