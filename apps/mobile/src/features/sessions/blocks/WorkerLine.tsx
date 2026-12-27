import type { PhoneRow } from '@mesa/core/phone';
import { Pressable, View } from 'react-native';
import { AgentLogo } from '@/components/AgentLogo';
import { StateDot } from '@/components/StateDot';
import type { RowAction } from '@/components/SwipeRow';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { needsYou, stateColor } from '../sessionState';
import { workerLine } from './crewWords';

/**
 * One worker of an open crew on one line, hung on the line from its parent's mark: its state, its
 * agent, its title, its project when different, and its state in a word; it opens its session.
 */
export function WorkerLine({
  row,
  parentProject,
  last,
  onPress,
  actions,
}: {
  row: PhoneRow;
  parentProject: PhoneRow['project'];
  /** The last worker ends the line. */
  last: boolean;
  onPress: () => void;
  actions: (RowAction & { name: string })[];
}) {
  const { title, project, state, word, label } = workerLine(row, parentProject);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityActions={actions.map(({ name, label }) => ({ name, label }))}
      onAccessibilityAction={(event) =>
        actions.find((a) => a.name === event.nativeEvent.actionName)?.run()
      }
      onPress={onPress}
      className="min-h-11 flex-row items-center gap-3 bg-card py-1.5 pr-4 pl-[25px] active:bg-accent"
    >
      <View
        className={cn('absolute top-0 left-[31.5px] w-px bg-border', last ? 'h-1/2' : 'bottom-0')}
      />
      <View className="rounded-full bg-card p-0.5">
        <StateDot color={stateColor(state, row.unread)} />
      </View>
      <AgentLogo agent={row.agent} size={15} />
      <View className="flex-1">
        <Text numberOfLines={1} className={cn('text-[15px]', row.unread && 'font-semibold')}>
          {title}
        </Text>
        {project ? (
          <Text numberOfLines={1} variant="muted">
            {project}
          </Text>
        ) : null}
      </View>
      <Text
        variant="muted"
        className={cn(
          needsYou(state) && 'text-state-waiting',
          state === 'failed' && 'text-state-failed',
        )}
      >
        {word}
      </Text>
    </Pressable>
  );
}
