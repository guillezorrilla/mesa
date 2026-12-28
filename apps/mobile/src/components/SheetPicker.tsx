import type { LucideIcon } from 'lucide-react-native';
import Check from 'lucide-react-native/icons/check';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { BottomSheet } from '@/components/BottomSheet';
import { SearchInput } from '@/components/SearchInput';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { haptic } from '@/lib/haptics';
import { matchesText } from '@/lib/matchesText';
import { cn } from '@/lib/utils';

export type PickerChoice<T = string> = {
  value: T;
  label: string;
  count?: number;
};

/** A single selection, with the current choice on the trigger and optional search in the sheet. */
export function SheetPicker<T extends string | undefined>({
  label,
  icon,
  choices,
  value,
  onChange,
  searchLabel,
  placeholder,
  variant = 'chip',
}: {
  label: string;
  icon: LucideIcon;
  choices: readonly PickerChoice<T>[];
  value: T;
  onChange: (value: T) => void;
  searchLabel?: string;
  /** When the current value is outside the list, do not claim the first option is selected. */
  placeholder?: string;
  variant?: 'chip' | 'primary' | 'filter' | 'row';
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const picked =
    choices.find((choice) => choice.value === value) ??
    (placeholder ? { value, label: placeholder } : choices[0]);
  if (!picked) return null;
  const close = () => {
    setOpen(false);
    setQuery('');
  };
  const pick = (next: T) => {
    if (next !== value) haptic('selection');
    onChange(next);
    close();
  };
  const filtered = query
    ? choices.filter((choice) => matchesText(query, choice.label, choice.value))
    : choices;
  const trigger = {
    accessibilityLabel: `${label}: ${picked.label}`,
    accessibilityHint: 'Opens the list to pick from',
    onPress: () => setOpen(true),
  };
  const primary = variant === 'primary';
  const tone = primary || picked !== choices[0] ? 'text-state-working' : 'text-muted-foreground';
  return (
    <>
      {variant === 'row' ? (
        <Pressable
          {...trigger}
          accessibilityRole="button"
          className="min-h-13 flex-row items-center gap-3 px-4 py-3 active:bg-accent"
        >
          <Icon as={icon} className="size-5 text-muted-foreground" />
          <Text className="font-medium">{label}</Text>
          <Text numberOfLines={2} className="flex-1 text-right text-muted-foreground">
            {picked.label}
          </Text>
          <Icon as={ChevronDown} className="size-4 text-muted-foreground" />
        </Pressable>
      ) : variant === 'chip' ? (
        <Button size="sm" variant="secondary" className="shrink" {...trigger}>
          <Icon as={icon} className="size-4" />
          <Text numberOfLines={1} className="shrink">
            {picked.label}
          </Text>
          <Icon as={ChevronDown} className="size-4" />
        </Button>
      ) : (
        <Pressable
          {...trigger}
          accessibilityRole="button"
          className={cn(
            'min-h-11 flex-row items-center gap-2 active:opacity-60',
            primary ? 'flex-1' : 'max-w-[44%]',
          )}
        >
          <Icon as={icon} className={cn(primary ? 'size-5' : 'size-4', tone)} />
          <Text
            numberOfLines={1}
            className={cn('shrink', primary ? 'text-lg font-semibold' : ['text-sm', tone])}
          >
            {picked.label}
          </Text>
          {primary ? <Icon as={ChevronDown} className="size-4 text-muted-foreground" /> : null}
        </Pressable>
      )}
      <BottomSheet
        title={label}
        open={open}
        onClose={close}
        header={
          searchLabel ? (
            <View className="px-4 pb-2">
              <SearchInput label={searchLabel} value={query} onChange={setQuery} />
            </View>
          ) : null
        }
      >
        {!filtered.length ? (
          <Text variant="muted" className="p-4 text-center">
            No matches.
          </Text>
        ) : null}
        {open &&
          filtered.map((choice) => {
            const selected = choice.value === picked.value;
            return (
              <Pressable
                key={choice.value ?? ''}
                accessibilityRole="button"
                accessibilityLabel={
                  choice.count === undefined ? choice.label : `${choice.label}, ${choice.count}`
                }
                accessibilityState={{ selected }}
                onPress={() => pick(choice.value)}
                className="min-h-12 flex-row items-center gap-3 px-4 py-2 active:bg-accent"
              >
                <Icon as={icon} className="size-4 text-muted-foreground" />
                <Text className="flex-1">{choice.label}</Text>
                {choice.count !== undefined ? (
                  <Text variant="muted" className="tabular-nums">
                    {choice.count}
                  </Text>
                ) : null}
                {selected ? <Icon as={Check} className="size-4 text-state-working" /> : null}
              </Pressable>
            );
          })}
      </BottomSheet>
    </>
  );
}
