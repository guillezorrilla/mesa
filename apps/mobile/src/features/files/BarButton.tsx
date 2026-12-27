import type { LucideIcon } from 'lucide-react-native';
import { Pressable } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

/** A word in the file screen's bar, with its mark: Edit, Cancel, Save. */
export function BarButton({
  label,
  icon,
  strong = false,
  disabled = false,
  onPress,
}: {
  label: string;
  icon?: LucideIcon;
  strong?: boolean;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ disabled }}
      disabled={disabled}
      onPress={onPress}
      hitSlop={6}
      className={cn(
        'min-h-9 flex-row items-center gap-1.5 px-2 active:opacity-70',
        disabled && 'opacity-40',
      )}
    >
      {icon ? <Icon as={icon} className="size-4 text-foreground" /> : null}
      <Text className={strong ? 'font-semibold' : 'font-medium'}>{label}</Text>
    </Pressable>
  );
}
