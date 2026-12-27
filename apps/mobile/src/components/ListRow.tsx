import ChevronRight from 'lucide-react-native/icons/chevron-right';
import type { ReactNode } from 'react';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';

/** The row opens a detail. An optional control beside it has its own touch and VoiceOver target. */
export function ListRow({
  title,
  accessibilityLabel,
  onPress,
  disabled,
  accessory,
  children,
}: {
  title: string;
  accessibilityLabel: string;
  onPress: () => void;
  disabled?: boolean;
  accessory?: ReactNode;
  children: ReactNode;
}) {
  return (
    <View className="flex-row items-center">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={accessibilityLabel}
        accessibilityState={{ disabled }}
        disabled={disabled}
        onPress={onPress}
        className="min-h-[72px] flex-1 flex-row items-center gap-3 px-4 py-3 active:bg-accent"
      >
        <View className="flex-1 gap-1.5">
          <Text numberOfLines={2} className="font-medium">
            {title}
          </Text>
          {children}
        </View>
        {accessory ? null : <Icon as={ChevronRight} className="size-4 text-muted-foreground" />}
      </Pressable>
      {accessory ? <View className="pr-4">{accessory}</View> : null}
    </View>
  );
}
