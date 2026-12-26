import type { MacPath } from '@mesa/core/phone';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { macPathText } from '../mac/macPathText';
import { MacPathLabel } from './connection/MacPathLabel';

/** Which path the phone takes to this Mac, opening how that line is doing (ConnectionScreen). */
export function MacPathRow({ path, onPress }: { path: MacPath; onPress: () => void }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`Connection: ${macPathText(path).spoken}`}
      onPress={onPress}
      className="min-h-11 flex-row items-center justify-between gap-x-4 active:opacity-70"
    >
      <Text className="text-muted-foreground">Connection</Text>
      <View className="flex-row items-center gap-1.5">
        <MacPathLabel path={path} />
        <Icon as={ChevronRight} className="size-4 text-muted-foreground" />
      </View>
    </Pressable>
  );
}
