import { useCallback } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** Every profile, and switching the app to one: `mesa profile use`, then a relaunch on it; false when it could not. */
export function useProfiles() {
  const { data: profiles, error, refresh } = useCommand('profile.list');
  const run = useRun();
  const platform = usePlatform();
  const switchTo = useCallback(
    async (name: string) => {
      if (!(await run('profile.use', { name }))) return false;
      await platform.profiles.switch(name);
      return true;
    },
    [run, platform],
  );
  return { profiles, error, refresh, switchTo };
}
