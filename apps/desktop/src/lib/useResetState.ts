import { type Dispatch, type SetStateAction, useState } from 'react';

/**
 * State that starts again from `initial` whenever `on` changes, before anything shows. For state a
 * `key` cannot reset, since a remount would lose the focus or the rest of the component's state.
 */
export function useResetState<T>(initial: T, on: unknown): [T, Dispatch<SetStateAction<T>>] {
  const [last, setLast] = useState({ on });
  const [value, setValue] = useState(initial);
  if (!Object.is(last.on, on)) {
    setLast({ on });
    setValue(initial);
  }
  return [value, setValue];
}
