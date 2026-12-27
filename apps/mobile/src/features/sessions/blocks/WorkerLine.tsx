import { agentLabel, type PhoneRow } from '@mesa/core/phone';
import { Pressable, View } from 'react-native';
import { AgentLogo } from '@/components/AgentLogo';
import { StateDot } from '@/components/StateDot';
import type { RowAction } from '@/components/SwipeRow';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { rowTitle } from '../rowTitle';
import { needsYou, stateColor } from '../sessionState';
import { workerWord } from './crewWords';

/**
 * One worker of an open crew on one line, hung on the line from its parent's mark: its state, its
 * agent, its title and its state in a word; it opens its session.
 */
export function WorkerLine({
  row,
  last,
  onPress,
  actions,
}: {
  row: PhoneRow;
  /** The last worker ends the line. */
  last: boolean;
  onPress: () => void;
  actions: (RowAction & { name: string })[];
}) {
  const title = rowTitle(row.title);
  const word = workerWord(row);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={[title, row.agent && agentLabel(row.agent), word, row.unread && 'unread']
        .filter(Boolean)
        .join(', ')}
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
        <StateDot color={stateColor(row.state, row.unread)} />
      </View>
      <AgentLogo agent={row.agent} size={15} />
      <Text numberOfLines={1} className={cn('flex-1 text-[15px]', row.unread && 'font-semibold')}>
        {title}
      </Text>
      <Text
        variant="muted"
        className={cn(
          needsYou(row.state) && 'text-state-waiting',
          row.state === 'failed' && 'text-state-failed',
        )}
      >
        {word}
      </Text>
    </Pressable>
  );
}
