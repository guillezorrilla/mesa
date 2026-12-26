import type { ReactNode } from 'react';
import { useWords } from './words';

/** Text of the place the window shows: "this Mac" is the machine's name while one is shown. */
export function PlaceText({ children }: { children: ReactNode }) {
  return <>{useWords()(children)}</>;
}
