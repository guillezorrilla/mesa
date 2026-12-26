import { useEffect, useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';

/**
 * Whether session `id` coordinates tasks: read again as its `state` changes, so tasks it made this
 * turn count when the turn ends.
 */
export function useCoordinates(id: string | undefined, state: string | undefined) {
  const run = useRun();
  const [coordinator, setCoordinator] = useState<string>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new state reads again.
  useEffect(() => {
    if (!id) return;
    let superseded = false;
    void run('tasks.list', { coordinator: id }).then((read) => {
      if (read && !superseded) setCoordinator(read.tasks.length ? id : undefined);
    });
    return () => {
      superseded = true;
    };
  }, [id, state, run]);
  return id !== undefined && coordinator === id;
}
