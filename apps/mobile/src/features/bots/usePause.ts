import { botLabel, type PhoneBot } from '@mesa/core/phone';
import { useTransition } from 'react';
import { Alert } from 'react-native';
import { haptic } from '@/lib/haptics';
import { SLOW_MS } from '../mac/slowCall';
import { useMac } from '../mac/useMac';

/** Pausing `bot`, which asks first, and resuming it, which does not; `onDone` reads it again. */
export function usePause(bot: PhoneBot, onDone: () => void) {
  const link = useMac();
  const [pending, start] = useTransition();
  const name = botLabel(bot.name);
  const set = (paused: boolean) =>
    start(async () => {
      try {
        await link.call({ method: 'bot-pause', bot: bot.id, paused }, SLOW_MS);
        haptic('success');
      } catch (error) {
        haptic('error');
        Alert.alert(`Could not ${paused ? 'pause' : 'resume'} ${name}`, (error as Error).message);
      }
      onDone();
    });
  const pause = () =>
    Alert.alert(
      `Pause ${name}?`,
      'Its rules, check-ins and new messages wait until you resume it. Workers that run carry on.',
      [
        { text: 'Cancel', style: 'cancel' },
        { text: 'Pause', onPress: () => set(true) },
      ],
    );
  return { pending, toggle: bot.paused ? () => set(false) : pause };
}
