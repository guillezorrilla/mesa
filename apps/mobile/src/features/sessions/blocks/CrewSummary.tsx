import type { PhoneRow } from '@mesa/core/phone';
import { Pressable } from 'react-native';
import { StateMarks } from '@/components/StateMarks';
import { Text } from '@/components/ui/text';
import { stateColor } from '../sessionState';
import { byUrgency, crewCounts, workerState } from './crewWords';

/** A folded crew on one line: each worker's state as a mark, and the counts in words; a tap opens it. */
export function CrewSummary({ workers, onPress }: { workers: PhoneRow[]; onPress: () => void }) {
  const counts = crewCounts(workers);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`Workers: ${counts}`}
      accessibilityHint="Shows each worker"
      onPress={onPress}
      className="min-h-11 flex-row items-center gap-3 pr-4 pb-2 pl-[27px] active:bg-accent"
    >
      <StateMarks
        marks={byUrgency(workers).map((row) => ({
          id: row.id,
          color: stateColor(workerState(row), row.unread),
        }))}
      />
      <Text variant="muted" className="flex-1">
        {counts}
      </Text>
    </Pressable>
  );
}
