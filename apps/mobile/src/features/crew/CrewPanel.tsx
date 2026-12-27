import type { PhoneCrew } from '@mesa/core/phone';
import { ScrollView, useWindowDimensions, View } from 'react-native';
import { Section } from '@/components/Section';
import { Separator } from '@/components/ui/separator';
import { byUrgency } from '../sessions/blocks/crewWords';
import { taskColor, taskOrder, taskWords } from './crewText';
import { TaskRow } from './TaskRow';
import { WorkerRow } from './WorkerRow';

/** The crew opened under its line: each worker, the most urgent first, then the task graph; it scrolls past half the screen. */
export function CrewPanel({ crew, open }: { crew: PhoneCrew; open: boolean }) {
  const { height } = useWindowDimensions();
  return (
    <ScrollView
      style={{ maxHeight: height / 2, display: open ? 'flex' : 'none' }}
      accessibilityElementsHidden={!open}
      importantForAccessibility={open ? 'auto' : 'no-hide-descendants'}
      className="border-t border-border"
      keyboardShouldPersistTaps="handled"
    >
      {byUrgency(crew.workers).map((worker, index) => (
        <View key={worker.id}>
          {index ? <Separator className="ml-4 w-auto" /> : null}
          <WorkerRow worker={worker} />
        </View>
      ))}
      {crew.tasks.length ? (
        <View className="border-t border-border px-4 pt-3">
          <Section title="Tasks">
            <View>
              {taskOrder(crew.tasks).map((task, index) => (
                <TaskRow
                  key={task.id}
                  task={task}
                  color={taskColor(task.state)}
                  words={taskWords(task, crew)}
                  first={index === 0}
                />
              ))}
            </View>
          </Section>
        </View>
      ) : null}
    </ScrollView>
  );
}
