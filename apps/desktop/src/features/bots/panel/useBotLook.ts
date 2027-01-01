import { useOptional } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/** When the bot `name` looks around and what it suggests, read again as sessions go on. */
export function useBotLook(name: string) {
  const look = useOptional('bots.look', { name });
  useSessionEvents(() => void look.refresh());
  return look;
}
