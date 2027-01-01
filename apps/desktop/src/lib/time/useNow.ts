import { useReducer } from 'react';
import { useEvery } from './useEvery';

/** How often what shows an age is drawn again. */
const EVERY_MS = 10_000;

/**
 * The time now (ms since the epoch), for an age or a time left on screen: read on every render, and
 * every `ms` by itself (a running clock passes 1000). This is the one place that reads the clock while rendering, so the
 * React Compiler leaves it out: elsewhere it would keep the first `Date.now()`, and the age would
 * stand still.
 */
export function useNow(ms = EVERY_MS) {
  'use no memo';
  const [, draw] = useReducer((times: number) => times + 1, 0);
  useEvery(draw, ms);
  return Date.now();
}
