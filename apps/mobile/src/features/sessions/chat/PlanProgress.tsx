import type { PhoneStep } from '@mesa/core/phone';
import Check from 'lucide-react-native/icons/check';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import Circle from 'lucide-react-native/icons/circle';
import ListChecks from 'lucide-react-native/icons/list-checks';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

export function PlanProgress({ plan }: { plan: NonNullable<PhoneStep['plan']> }) {
  const [open, setOpen] = useState(false);
  const done = plan.filter((task) => task.status === 'completed').length;
  const active = plan.find((task) => task.status === 'in_progress');
  return (
    <View className="rounded-2xl border border-border bg-card px-3">
      <Pressable
        accessibilityRole="button"
        accessibilityState={{ expanded: open }}
        onPress={() => setOpen(!open)}
        className="min-h-11 flex-row items-center gap-2"
      >
        <Icon as={ListChecks} className="size-4 text-primary" />
        <Text className="text-sm font-medium">
          {done} of {plan.length}
        </Text>
        <Text numberOfLines={1} className="flex-1 text-sm text-muted-foreground">
          {active?.text ?? (done === plan.length ? 'Plan complete' : 'Plan')}
        </Text>
        <Icon
          as={ChevronRight}
          className={cn('size-4 text-muted-foreground', open && 'rotate-90')}
        />
      </Pressable>
      {open ? (
        <View className="gap-2 pb-3">
          {plan.map((task, index) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: plan entries have no id and no local state.
            <View key={index} className="flex-row items-start gap-2">
              <Icon
                as={task.status === 'completed' ? Check : Circle}
                className={cn(
                  'mt-1 size-3.5',
                  task.status === 'completed' ? 'text-state-done' : 'text-muted-foreground',
                )}
              />
              <Text
                accessibilityLabel={`${task.status.replace('_', ' ')}: ${task.text}`}
                className={cn('flex-1 text-sm', task.status === 'in_progress' && 'font-semibold')}
              >
                {task.text}
              </Text>
            </View>
          ))}
        </View>
      ) : null}
    </View>
  );
}
