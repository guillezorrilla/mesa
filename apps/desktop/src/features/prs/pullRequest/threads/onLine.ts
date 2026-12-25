import type { ReactNode } from 'react';
import type { Place } from './threadPlace';

/** What shows under a line of the diff: a thread, a draft of mine, or a comment being written. */
export type OnLine = {
  key: string;
  /** Its line; an `outdated` one is on none any more. */
  place: Place & { outdated?: boolean };
  /** Whether it counts as a comment on its file. */
  counts: boolean;
  /** `placed`: it is on no line, so it says its own place. */
  draw: (placed: boolean) => ReactNode;
};
