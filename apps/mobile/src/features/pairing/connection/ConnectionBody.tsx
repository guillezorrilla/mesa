import type { MacPath } from '@mesa/core/phone';
import { useSyncExternalStore } from 'react';
import { View } from 'react-native';
import { Screen } from '@/components/Screen';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import type { CallLog } from '../../mac/callLog';
import { MacPathLabel } from '../MacPathLabel';
import { connectionText } from './connectionText';
import { timeParts, usualTime } from './usualTime';

/** The path in use, one sentence on how the line is doing, and the usual time of a call. */
export function ConnectionBody({ name, path, log }: { name: string; path: MacPath; log: CallLog }) {
  const events = useSyncExternalStore(log.subscribe, log.events);
  const { text, trouble } = connectionText(name, path, events, useNow());
  const usual = usualTime(events);
  const [time, unit] = usual === undefined ? [] : timeParts(usual);
  return (
    <Screen className="gap-8 px-5 py-6">
      <View className="gap-2">
        <MacPathLabel path={path} />
        <Text className={trouble ? 'text-state-waiting' : undefined}>{text}</Text>
      </View>
      {/* One VoiceOver stop: the time and what it is. */}
      <View accessible className="gap-1">
        {time ? (
          <Text className="text-5xl font-semibold tabular-nums">
            {time}
            <Text className="text-lg font-medium text-muted-foreground"> {unit}</Text>
          </Text>
        ) : (
          <Text className="text-xl font-medium">No call answered yet</Text>
        )}
        {time ? <Text variant="muted">Usual time of a call</Text> : null}
      </View>
    </Screen>
  );
}
