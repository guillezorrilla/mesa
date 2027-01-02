import type { PhoneGroup } from '@mesa/core/phone';
import { useTransition } from 'react';
import { Alert } from 'react-native';
import { haptic } from '@/lib/haptics';
import { SLOW_MS } from '../../mac/slowCall';
import { useMac } from '../../mac/useMac';

/** Stops every turn in the group's open chat, and what waits for one; `onDone` reads it again. */
export function useGroupStop({ chat, name }: PhoneGroup, onDone: () => void) {
  const link = useMac();
  const [pending, start] = useTransition();
  const stop = () =>
    start(async () => {
      try {
        const { warning } = await link.call({ method: 'bot-group-stop', id: chat }, SLOW_MS);
        haptic(warning ? 'error' : 'success');
        if (warning) Alert.alert('Not everything stopped', warning);
      } catch (error) {
        haptic('error');
        Alert.alert(`Could not stop ${name}`, (error as Error).message);
      }
      onDone();
    });
  return { pending, stop };
}
