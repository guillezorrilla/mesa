import { type PhoneRow, projectLabel, relativeAgo } from '@mesa/core/phone';
import { View } from 'react-native';
import { ContextRing } from '@/components/ContextRing';
import { StateDot } from '@/components/StateDot';
import { Text } from '@/components/ui/text';
import { stateColor, stateWords } from './sessionState';

/** A session's state, since when, its project, and how full its context window is. */
export function SessionHeader({ row, now }: { row: PhoneRow; now: number }) {
  return (
    <View className="flex-row items-center gap-3">
      <View className="flex-1 gap-1">
        <View className="flex-row items-center gap-2">
          <StateDot color={stateColor(row.state, row.unread)} />
          <Text className="font-medium">{stateWords(row.state)}</Text>
          <Text variant="muted">{relativeAgo(row.since, now)}</Text>
        </View>
        {row.project ? <Text variant="muted">{projectLabel(row.project)}</Text> : null}
      </View>
      {row.context !== null ? (
        <View className="items-center gap-0.5">
          <ContextRing percent={row.context} />
          <Text className="text-xs text-muted-foreground">Context used</Text>
        </View>
      ) : null}
    </View>
  );
}
