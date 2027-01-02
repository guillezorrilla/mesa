import type { CallResult } from '@mesa/core/phone';
import { Stack } from 'expo-router';
import { use } from 'react';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Screen } from '@/components/Screen';
import type { MacRead } from '../../mac/tryCall';
import { ReadError } from '../ReadError';
import { ItemBody } from './ItemBody';
import { ItemDock } from './ItemDock';

/** An item over the place that answers it, or why it cannot be read. */
export function ItemView({
  read,
  mac,
  need,
  onChange,
}: {
  read: Promise<MacRead<CallResult<'bot-item'>>>;
  mac: string;
  need?: string;
  onChange: () => void;
}) {
  const { result: item, error } = use(read);
  return (
    <KeyboardScreen
      bar={item ? <ItemDock item={item} mac={mac} need={need} onChange={onChange} /> : null}
    >
      <Stack.Screen options={{ title: item ? `#${item.number}` : 'Item' }} />
      <Screen className="gap-6">
        {error || !item ? <ReadError text={error} again={onChange} /> : null}
        {item ? <ItemBody item={item} mac={mac} /> : null}
      </Screen>
    </KeyboardScreen>
  );
}
