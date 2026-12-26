import { useReducer } from 'react';
import { useRepeatWhileActive } from './useRepeatWhileActive';

/** How often what shows an age is drawn again. */
const EVERY_MS = 10_000;

/**
 * The time now, for an age on screen: read on every render and every EVERY_MS by itself. The React
 * Compiler leaves it out, as it would keep the first `Date.now()`. As the desktop's useNow.
 */
export function useNow() {
  'use no memo';
  const [, draw] = useReducer((times: number) => times + 1, 0);
  useRepeatWhileActive(EVERY_MS, draw);
  return Date.now();
}
