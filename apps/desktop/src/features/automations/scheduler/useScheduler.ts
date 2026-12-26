import { useState } from 'react';
import { useCall, useCommand } from '@/lib/calls/useCommand';

/**
 * Mesa's scheduler: whether it is there to run anything, and its install. Every screen reads it
 * here, and a change shows on all of them at once.
 */
export function useScheduler() {
  const { data, error, refreshEverywhere } = useCommand('automations.status');
  const call = useCall();
  const [installing, setInstalling] = useState(false);
  const [failed, setFailed] = useState<string>();
  return {
    data,
    error,
    refresh: refreshEverywhere,
    /** Nothing runs by itself, in a few words why; undefined while it is there or not known yet. */
    missing:
      data && !data.loaded
        ? `Scheduler ${data.installed ? 'not running' : 'not installed'}`
        : undefined,
    installing,
    /** Why the last install did not work. */
    failed,
    /** Only ever from a click. Resolves to whether it worked; `failed` has why not. */
    install: async () => {
      setInstalling(true);
      const result = await call('automations.install');
      setFailed(result.ok ? undefined : result.error.message);
      if (result.ok) await refreshEverywhere();
      setInstalling(false);
      return result.ok;
    },
  };
}
export type Scheduler = ReturnType<typeof useScheduler>;
