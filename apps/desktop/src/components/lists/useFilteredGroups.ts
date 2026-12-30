import { useState } from 'react';
import { useToggleSet } from '@/lib/useToggleSet';

/** Matches start expanded. Folding search results never changes the unfiltered list. */
export function useFilteredGroups(query: string) {
  const [closed, toggle, setClosed] = useToggleSet();
  const [hidden, hide, setHidden] = useToggleSet();
  const [previous, setPrevious] = useState(query);
  if (previous !== query) {
    setPrevious(query);
    if (hidden.size) setHidden(new Set());
  }
  function disclosure(name: string) {
    return query
      ? { open: !hidden.has(name), toggle: () => hide(name) }
      : { open: !closed.has(name), toggle: () => toggle(name) };
  }
  function reveal(names: string[]) {
    for (const set of [setClosed, setHidden]) {
      set((last) => new Set([...last].filter((name) => !names.includes(name))));
    }
  }
  return { disclosure, reveal };
}
