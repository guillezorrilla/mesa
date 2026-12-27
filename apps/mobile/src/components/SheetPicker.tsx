import type { LucideIcon } from 'lucide-react-native';
import Check from 'lucide-react-native/icons/check';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { BottomSheet } from '@/components/BottomSheet';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { haptic } from '@/lib/haptics';

/**
 * One choice of a list too long for chips: a button that names the picked one, or `all` when none
 * is, over a sheet with every choice and how many it holds.
 */
export function SheetPicker({
  label,
  icon,
  all,
  choices,
  value,
  onChange,
}: {
  /** What is being chosen: the sheet's title. */
  label: string;
  icon: LucideIcon;
  all: { label: string; count: number };
  choices: readonly { value: string; label: string; count: number }[];
  value: string | undefined;
  onChange: (value: string | undefined) => void;
}) {
  const [open, setOpen] = useState(false);
  const picked = choices.find((choice) => choice.value === value);
  const pick = (next: string | undefined) => {
    if (next !== value) haptic('selection');
    onChange(next);
    setOpen(false);
  };
  return (
    <>
      <Button
        size="sm"
        variant="secondary"
        className="shrink"
        accessibilityLabel={`${label}: ${(picked ?? all).label}`}
        accessibilityHint="Opens the list to pick from"
        onPress={() => setOpen(true)}
      >
        <Icon as={icon} className="size-4" />
        <Text numberOfLines={1} className="shrink">
          {(picked ?? all).label}
        </Text>
        <Icon as={ChevronDown} className="size-4" />
      </Button>
      <BottomSheet title={label} open={open} onClose={() => setOpen(false)}>
        {[{ value: undefined, ...all }, ...choices].map((choice) => {
          const selected = choice.value === picked?.value;
          return (
            <Pressable
              key={choice.value ?? ''}
              accessibilityRole="button"
              accessibilityLabel={`${choice.label}, ${choice.count}`}
              accessibilityState={{ selected }}
              onPress={() => pick(choice.value)}
              className="min-h-12 flex-row items-center gap-3 px-4 active:bg-accent"
            >
              <Icon as={icon} className="size-4 text-muted-foreground" />
              <Text numberOfLines={1} className="flex-1">
                {choice.label}
              </Text>
              <Text variant="muted" className="tabular-nums">
                {choice.count}
              </Text>
              <View className="size-4">
                {selected ? <Icon as={Check} className="size-4" /> : null}
              </View>
            </Pressable>
          );
        })}
      </BottomSheet>
    </>
  );
}
