import type { TreeRow } from '@mesa/core';
import { useEffect, useRef, useState } from 'react';

/**
 * A session the app just opened is looked for at once, not at the next two-second look. Answers
 * whether that look is over, so a selected session with no row is gone and not only new.
 */
export function useLookForSelected(
  selectedSession: string | undefined,
  rows: TreeRow[] | undefined,
  look: () => Promise<void>,
) {
  const lookedFor = useRef<string>(undefined);
  const [looked, setLooked] = useState<{ id: string; before: TreeRow[] }>();
  useEffect(() => {
    const id = selectedSession;
    if (!id || !rows || rows.some((row) => row.id === id) || lookedFor.current === id) return;
    lookedFor.current = id;
    void look().then(() => setLooked({ id, before: rows }));
  }, [selectedSession, rows, look]);
  // A look that failed left the rows as they were.
  return !!selectedSession && looked?.id === selectedSession && rows !== looked.before;
}
