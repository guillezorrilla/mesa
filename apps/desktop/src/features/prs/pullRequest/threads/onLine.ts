import type { ReactNode } from 'react';
import type { Place } from './threadPlace';

/** What shows under a line of the diff: a thread, a finding, a draft of mine, an answer, or a field. */
export type OnLine = {
  key: string;
  place: Place;
  /** Whether it counts as a comment on its file. */
  counts: boolean;
  /** `placed`: it is on no line, so it says its own place. */
  draw: (placed: boolean) => ReactNode;
};
