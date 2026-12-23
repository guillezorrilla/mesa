import { useCommand } from '@/lib/calls/useCommand';
import { useScheduler } from './scheduler/useScheduler';

/** The profile's rules and its scheduler, refreshed together after a change. */
export function useAutomations() {
  const rules = useCommand('automations.list');
  const scheduler = useScheduler();
  const refresh = () => {
    void rules.refresh();
    void scheduler.refresh();
  };
  return { rules, scheduler, refresh };
}

export type Automations = ReturnType<typeof useAutomations>;
