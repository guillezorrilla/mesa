import type { PhoneStep } from '@mesa/core/phone';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { PathText } from '@/components/PathText';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { StepDetail } from './StepDetail';
import { stepIcon } from './stepIcon';
import { failed as hasFailed, stepLabel } from './stepWords';

/** Every step opens in place, including edits whose recorded lines may differ from Git now. */
export function StepLine({ id, step }: { id: string; step: PhoneStep }) {
  const [open, setOpen] = useState(false);
  const { verb, target } = stepLabel(step);
  const failed = hasFailed(step);
  const edit = step.type === 'edit';
  const counts = edit ? `, ${step.added} added, ${step.removed} removed` : '';
  return (
    <View className="gap-1.5">
      <Pressable
        onPress={() => setOpen(!open)}
        accessibilityRole="button"
        accessibilityState={{ expanded: open }}
        accessibilityLabel={`${verb} ${target}${counts}${failed ? ', failed' : ''}`}
        className="min-h-11 flex-row items-center gap-2 active:opacity-70"
      >
        <Icon
          as={stepIcon(step)}
          className={cn('size-[15px]', failed ? 'text-destructive' : 'text-muted-foreground')}
        />
        {edit ? (
          <>
            <View className="flex-1">
              <PathText path={step.path} />
            </View>
            <Text className="font-mono text-xs text-state-done">+{step.added}</Text>
            <Text className="font-mono text-xs text-state-failed">-{step.removed}</Text>
          </>
        ) : (
          <Text numberOfLines={1} className="flex-1 text-sm">
            <Text className="text-sm text-muted-foreground">{verb} </Text>
            {target}
          </Text>
        )}
        {!edit && step.elapsedMs !== undefined && step.elapsedMs >= 1000 ? (
          <Text className="text-xs text-muted-foreground">
            {Math.round(step.elapsedMs / 1000)}s
          </Text>
        ) : null}
        <Icon
          as={ChevronRight}
          className={cn('size-3.5 text-muted-foreground', open && 'rotate-90')}
        />
      </Pressable>
      {open ? (
        <View className={edit ? 'gap-1' : 'ml-6'}>
          <StepDetail key={step.type === 'thought' ? step.line : step.status} id={id} step={step} />
        </View>
      ) : null}
    </View>
  );
}
