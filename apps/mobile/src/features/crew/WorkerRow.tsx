import { agentLabel, type PhoneWorker } from '@mesa/core/phone';
import { router } from 'expo-router';
import { Pressable, View } from 'react-native';
import { AgentMark } from '@/components/AgentMark';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { workerState } from '../sessions/blocks/crewWords';
import { rowTitle } from '../sessions/rowTitle';
import { needsYou, stateColor, stateWords } from '../sessions/sessionState';
import { inTurn, reportColor, reportWord } from './crewText';
import { MergeButton } from './MergeButton';

/**
 * One worker of the open crew: its agent and state, its last words and its branch, which open its
 * session; Answer while it asks, and Merge when it has a branch.
 */
export function WorkerRow({ worker }: { worker: PhoneWorker }) {
  const title = rowTitle(worker.title);
  const state = workerState(worker);
  const asks = needsYou(worker.state);
  const open = () => router.push(`/agents/${worker.id}`);
  return (
    <View className="flex-row gap-3 px-4 py-3">
      <AgentMark agent={worker.agent} stateColor={stateColor(state)} />
      <View className="flex-1 gap-2">
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={[
            title,
            worker.agent && agentLabel(worker.agent),
            stateWords(state),
            worker.report && `${reportWord(worker.report)}: ${worker.report.message}`,
            worker.branch && `branch ${worker.branch}`,
          ]
            .filter(Boolean)
            .join(', ')}
          onPress={open}
          className="gap-0.5 active:opacity-70"
        >
          <View className="flex-row items-center gap-2">
            <Text numberOfLines={1} className="flex-1 font-medium">
              {title}
            </Text>
            <Text variant="muted" className={needsYou(state) ? 'text-state-waiting' : undefined}>
              {stateWords(state)}
            </Text>
          </View>
          {worker.report ? (
            <Text numberOfLines={3} variant="muted">
              <Text className={`text-sm font-medium ${reportColor(worker.report)}`}>
                {reportWord(worker.report)}
              </Text>{' '}
              {worker.report.message}
            </Text>
          ) : null}
          {worker.branch ? (
            <Text numberOfLines={1} className="font-mono text-xs text-muted-foreground">
              {worker.branch}
            </Text>
          ) : null}
        </Pressable>
        {asks ? (
          <Button
            size="sm"
            className="self-start"
            accessibilityLabel={`Answer ${title}`}
            onPress={open}
          >
            <Text>Answer</Text>
          </Button>
        ) : worker.branch ? (
          <MergeButton
            worker={worker.id}
            branch={worker.branch}
            // Mesa refuses a merge while the worker is in its turn, as the desktop's Merge does.
            inTurn={inTurn(worker.state)}
          />
        ) : null}
      </View>
    </View>
  );
}
