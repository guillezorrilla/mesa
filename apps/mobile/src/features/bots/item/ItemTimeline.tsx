import { type PhoneBotItem, shortAgo, telling } from '@mesa/core/phone';
import { View } from 'react-native';
import { Section } from '@/components/Section';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { entryLine } from './itemLook';

/** What happened to an item, oldest first, the person's comments and its bot's among it. */
export function ItemTimeline({ activity, earlier }: Pick<PhoneBotItem, 'activity' | 'earlier'>) {
  const now = useNow();
  return (
    <Section title="Activity">
      {earlier ? <Text variant="muted">{earlier} earlier entries are on your Mac.</Text> : null}
      {telling(activity, () => '').map((entry, index) => {
        const { line, said } = entryLine(entry);
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: entries are only ever added at the end
          <View key={index} accessible className="gap-1 py-1">
            <View className="flex-row gap-3">
              <Text variant="muted" className="flex-1">
                {line}
              </Text>
              <Text variant="muted" className="tabular-nums">
                {shortAgo(entry.at, now)}
              </Text>
            </View>
            {said ? <Text selectable>{said}</Text> : null}
          </View>
        );
      })}
    </Section>
  );
}
