import type { Bot } from '@mesa/core';
import { useBotDetail } from '../useBotDetail';

export function useBotSchedule(bot: Bot, onChanged: () => void) {
  const detail = useBotDetail(bot);
  const refresh = async () => {
    onChanged();
    await detail.refresh();
  };
  return { detail, refresh };
}
