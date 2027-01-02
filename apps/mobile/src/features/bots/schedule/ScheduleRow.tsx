import { inTrouble, nextAt, runWords, stamp, wentWords } from '@mesa/core/phone';
import type { LucideIcon } from 'lucide-react-native';
import CalendarCheck from 'lucide-react-native/icons/calendar-check';
import CalendarClock from 'lucide-react-native/icons/calendar-clock';
import CalendarDays from 'lucide-react-native/icons/calendar-days';
import CalendarRange from 'lucide-react-native/icons/calendar-range';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import HeartPulse from 'lucide-react-native/icons/heart-pulse';
import ScanEye from 'lucide-react-native/icons/scan-eye';
import Zap from 'lucide-react-native/icons/zap';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import type { ScheduleLine } from './scheduleRows';

const ICONS: Record<ScheduleLine['kind'], LucideIcon> = {
  clock: CalendarClock,
  event: Zap,
  heartbeat: HeartPulse,
  daily: CalendarCheck,
  weekly: CalendarDays,
  monthly: CalendarRange,
  look: ScanEye,
};

/** One way the bot wakes by itself: when, and what comes next; a tap opens how its last runs went. */
export function ScheduleRow({ line, now }: { line: ScheduleLine; now: number }) {
  const [open, setOpen] = useState(false);
  const { name, when, on, next, last, past } = line;
  const failing = on && (last?.status === 'failed' || inTrouble(last?.checked));
  const state = !on ? 'Off' : failing ? 'Failing' : undefined;
  const details = [on && when, on && next && `Next ${nextAt(next, now)}`].filter(Boolean);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={[name, state, ...details].filter(Boolean).join(', ')}
      accessibilityState={{ expanded: open }}
      onPress={() => setOpen(!open)}
      className="min-h-14 flex-row items-start gap-3 px-4 py-3 active:bg-accent"
    >
      <Icon as={ICONS[line.kind]} className="mt-0.5 size-5 text-muted-foreground" />
      <View className="flex-1 gap-0.5">
        <Text>{name}</Text>
        {details.length ? <Text variant="muted">{details.join('\n')}</Text> : null}
        {open ? (
          <View className="gap-1 pt-2">
            {past.length ? (
              past.map((run) => (
                <Text key={run.at} variant="muted">
                  {stamp(run.at, now)}: {wentWords(run)}
                </Text>
              ))
            ) : (
              <Text variant="muted">{runWords({ next: null, last }, now)}</Text>
            )}
          </View>
        ) : null}
      </View>
      {state ? (
        <Text variant="muted" className={cn(failing && 'text-state-failed')}>
          {state}
        </Text>
      ) : null}
      <Icon
        as={open ? ChevronDown : ChevronRight}
        className="mt-0.5 size-4 text-muted-foreground"
      />
    </Pressable>
  );
}
