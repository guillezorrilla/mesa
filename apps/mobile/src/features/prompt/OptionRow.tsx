import type { PromptQuestion } from '@mesa/core/phone';
import Check from 'lucide-react-native/icons/check';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { haptic } from '@/lib/haptics';
import { cn } from '@/lib/utils';

/** One option of a question: a round mark where one is chosen, a square one where any number is. */
export function OptionRow({
  option,
  multi,
  picked,
  disabled,
  onPress,
}: {
  option: PromptQuestion['options'][number];
  multi: boolean;
  picked: boolean;
  disabled: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      role={multi ? 'checkbox' : 'radio'}
      accessibilityState={{ checked: picked, disabled }}
      accessibilityLabel={[option.label, option.description].filter(Boolean).join(', ')}
      disabled={disabled}
      onPress={() => {
        haptic('selection');
        onPress();
      }}
      className={cn(
        'min-h-11 flex-row items-start gap-3 rounded-[10px] border px-3 py-2.5 active:opacity-70',
        picked ? 'border-foreground' : 'border-border',
      )}
    >
      <View
        className={cn(
          'mt-0.5 size-5 items-center justify-center border',
          multi ? 'rounded-[5px]' : 'rounded-full',
          picked ? 'border-primary bg-primary' : 'border-input',
        )}
      >
        {picked ? <Icon as={Check} className="size-3.5 text-primary-foreground" /> : null}
      </View>
      <View className="flex-1 gap-0.5">
        <Text className="font-medium">{option.label}</Text>
        {option.description ? <Text variant="muted">{option.description}</Text> : null}
      </View>
    </Pressable>
  );
}
