import type { ReactNode } from 'react';
import { ScrollView, View } from 'react-native';
import { StateDot } from '@/components/StateDot';
import { Text } from '@/components/ui/text';

/**
 * The card a prompt waits in where the reply bar was: who asks, led by the waiting dot, with
 * `count` beside it; what is asked, which scrolls when it is long; and its buttons (`foot`).
 */
export function DockCard({
  says,
  count,
  foot,
  children,
}: {
  says: string;
  count?: string;
  foot: ReactNode;
  children: ReactNode;
}) {
  return (
    <View className="mx-2.5 mb-2 max-h-[74%] shrink gap-3 rounded-[20px] border border-border bg-card p-3.5">
      <View className="flex-row items-center gap-2">
        <StateDot color="bg-state-waiting" />
        <Text numberOfLines={1} className="flex-1 font-medium text-sm text-state-waiting">
          {says}
        </Text>
        {count ? <Text className="text-muted-foreground text-sm tabular-nums">{count}</Text> : null}
      </View>
      <ScrollView
        className="shrink grow-0"
        contentContainerClassName="gap-3"
        keyboardShouldPersistTaps="handled"
      >
        {children}
      </ScrollView>
      {foot}
    </View>
  );
}
