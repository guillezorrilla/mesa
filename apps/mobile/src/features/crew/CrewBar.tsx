import type { PhoneCrew } from '@mesa/core/phone';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { Suspense, use, useState } from 'react';
import { Pressable, View } from 'react-native';
import { StateMarks } from '@/components/StateMarks';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { byUrgency, workerState } from '../sessions/blocks/crewWords';
import { stateColor } from '../sessions/sessionState';
import { CrewPanel } from './CrewPanel';
import { crewLine } from './crewText';
import { useCrew } from './useCrew';

/** A coordinator's crew under its title, read on its own so the conversation shows first. */
export function CrewBar({ id }: { id: string }) {
  const crew = useCrew(id);
  return (
    <Suspense fallback={null}>
      <CrewBarRead read={crew} />
    </Suspense>
  );
}

/**
 * One line with each worker's state as a mark and who needs you in words; a tap opens the crew in
 * place under it. Nothing for a session with no worker and no task.
 */
function CrewBarRead({ read }: { read: Promise<PhoneCrew | undefined> }) {
  const crew = use(read);
  const [open, setOpen] = useState(false);
  if (!crew?.workers.length && !crew?.tasks.length) return null;
  const { words, needsYou } = crewLine(crew);
  return (
    <View className="shrink border-b border-border bg-card">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={`Crew: ${words}`}
        accessibilityState={{ expanded: open }}
        onPress={() => setOpen(!open)}
        className="min-h-12 flex-row items-center gap-3 px-4 active:bg-accent"
      >
        {crew.workers.length ? (
          <StateMarks
            marks={byUrgency(crew.workers).map((worker) => ({
              id: worker.id,
              color: stateColor(workerState(worker)),
            }))}
          />
        ) : null}
        <Text
          numberOfLines={1}
          variant="muted"
          className={cn('flex-1', needsYou && 'font-medium text-state-waiting')}
        >
          {words}
        </Text>
        <Icon as={open ? ChevronDown : ChevronRight} className="size-4 text-muted-foreground" />
      </Pressable>
      {/* Folding must keep pending merges and their results mounted. */}
      <CrewPanel crew={crew} open={open} />
    </View>
  );
}
