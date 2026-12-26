import { useCommand } from '@/lib/calls/useCommand';

export function useBotSchedule(name: string, onChanged: () => void) {
  const detail = useCommand('bots.show', { name });
  const refresh = async () => {
    onChanged();
    await detail.refresh();
  };
  return { detail, refresh };
}
