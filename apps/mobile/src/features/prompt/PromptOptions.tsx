import type { PhonePrompt } from '@mesa/core/phone';
import { View } from 'react-native';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

type Option = Extract<PhonePrompt, { status: 'pending' }>['options'][number];

/**
 * A permission's options as buttons, the first (Allow) filled: two stand side by side with it at
 * the right, under the thumb; more, or ones that say what they mean, stand under each other.
 */
export function PromptOptions({
  options,
  onChoose,
}: {
  options: Option[];
  onChoose: (option: Option) => void;
}) {
  const beside = options.length === 2 && !options.some((o) => o.description);
  return (
    <View className={beside ? 'flex-row-reverse gap-2' : 'gap-2'}>
      {options.map((option, index) => (
        <Button
          key={option.id}
          variant={index === 0 ? 'default' : 'secondary'}
          className={cn(beside && 'flex-1', option.description && 'flex-col items-start gap-0.5')}
          accessibilityLabel={[option.label, option.description].filter(Boolean).join(', ')}
          onPress={() => onChoose(option)}
        >
          <Text>{option.label}</Text>
          {option.description ? (
            <Text className="font-normal text-sm opacity-80">{option.description}</Text>
          ) : null}
        </Button>
      ))}
    </View>
  );
}
