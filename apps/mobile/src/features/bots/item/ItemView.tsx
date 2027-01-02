import type { CallResult } from '@mesa/core/phone';
import { Stack } from 'expo-router';
import { use } from 'react';
import { ErrorNote } from '@/components/ErrorNote';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import type { MacRead } from '../../mac/tryCall';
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
        {error ? <ErrorNote text={error} /> : null}
        {item ? <ItemBody item={item} mac={mac} /> : null}
        {item ? null : (
          <Button onPress={onChange}>
            <Text>Try again</Text>
          </Button>
        )}
      </Screen>
    </KeyboardScreen>
  );
}
