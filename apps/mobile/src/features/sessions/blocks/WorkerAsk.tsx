import type { PhoneRow } from '@mesa/core/phone';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { rowTitle } from '../rowTitle';
import { stateWords } from '../sessionState';

/** What a worker of a crew asks, on its parent's block in the waiting tone; it opens that worker. */
export function WorkerAsk({ row, onPress }: { row: PhoneRow; onPress: () => void }) {
  const title = rowTitle(row.title);
  const asks = row.ask ?? stateWords(row.state);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`${title} asks: ${asks}`}
      onPress={onPress}
      className="mx-3 mb-3 min-h-11 flex-row items-center gap-2.5 rounded-lg bg-state-waiting/12 py-2.5 pr-2 pl-3 active:opacity-70"
    >
      <View className="flex-1">
        <Text numberOfLines={1} className="text-sm font-semibold text-state-waiting">
          {title} asks
        </Text>
        <Text numberOfLines={3} className="text-[15px]">
          {asks}
        </Text>
      </View>
      <Icon as={ChevronRight} className="size-4" />
    </Pressable>
  );
}
