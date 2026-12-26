import { type RefObject, useLayoutEffect, useRef } from 'react';

/**
 * The latest `value`, for a handler that keeps its identity or answers later. An effect reads it
 * with `useEffectEvent` instead.
 */
export function useLatest<T>(value: T): RefObject<T> {
  const latest = useRef(value);
  useLayoutEffect(() => {
    latest.current = value;
  });
  return latest;
}
