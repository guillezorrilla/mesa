import { botLabel, type CallResult, type PhoneBotSchedule, waitWords } from '@mesa/core/phone';
import { Stack } from 'expo-router';
import Clock from 'lucide-react-native/icons/clock';
import GitPullRequest from 'lucide-react-native/icons/git-pull-request';
import { Suspense, use } from 'react';
import { View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { Screen } from '@/components/Screen';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { useOnFocus } from '@/lib/useOnFocus';
import { useRepeatWhileActive } from '@/lib/useRepeatWhileActive';
import type { MacRead } from '../../mac/tryCall';
import { useMacRead } from '../../mac/useMacRead';
import { ReadError } from '../ReadError';
import { RowGroup } from '../RowGroup';
import { ScheduleRow } from './ScheduleRow';
import { scheduleLines } from './scheduleRows';

/** When a bot works by itself and how that went, to read: it is changed on the Mac. */
export function ScheduleScreen({ bot, name }: { bot: string; name: string }) {
  const { answer, again } = useMacRead({ method: 'bot-schedule', bot });
  useOnFocus(again);
  useRepeatWhileActive(60_000, again);
  return (
    <>
      <Stack.Screen options={{ title: `${botLabel(name)}'s schedule` }} />
      <Suspense fallback={<BusyScreen label="Reading its schedule..." />}>
        <Read read={answer} again={again} />
      </Suspense>
    </>
  );
}

function Read({
  read,
  again,
}: {
  read: Promise<MacRead<CallResult<'bot-schedule'>>>;
  again: () => void;
}) {
  const { result, error } = use(read);
  return (
    <Screen className="gap-6">
      {error || !result ? <ReadError text={error} again={again} /> : null}
      {result ? <Schedule schedule={result} /> : null}
    </Screen>
  );
}

function Schedule({ schedule }: { schedule: PhoneBotSchedule }) {
  const now = useNow();
  const { paused, installed, aimed, waits } = schedule;
  const { automations, own, look } = scheduleLines(schedule);
  const note = paused
    ? 'This bot is paused. Its schedule waits until you resume it.'
    : !installed &&
      'Scheduled runs are off on this Mac. Turn on the scheduler in Mesa to run them automatically.';
  return (
    <>
      {note ? <Text variant="muted">{note}</Text> : null}
      <RowGroup
        title="Automations"
        line={
          automations.length
            ? undefined
            : 'Nothing yet: a rule asks it something on a schedule or an event.'
        }
      >
        {automations.map((line) => (
          <ScheduleRow key={line.key} line={line} now={now} />
        ))}
      </RowGroup>
      {waits.length ? (
        <RowGroup title="Waits">
          {waits.map((wait) => (
            <View key={wait.id} accessible className="min-h-14 flex-row gap-3 px-4 py-3">
              <Icon
                as={wait.url ? GitPullRequest : Clock}
                className="mt-0.5 size-5 text-muted-foreground"
              />
              <View className="flex-1 gap-0.5">
                <Text>{wait.note}</Text>
                <Text variant="muted">{waitWords(wait, now, paused)}</Text>
              </View>
            </View>
          ))}
        </RowGroup>
      ) : null}
      <RowGroup
        title="Works on its own"
        line={aimed ? undefined : 'Give it a goal first: it wakes by itself to work toward one.'}
      >
        {own.map((line) => (
          <ScheduleRow key={line.key} line={line} now={now} />
        ))}
      </RowGroup>
      <RowGroup title="Looks around">
        <ScheduleRow line={look} now={now} />
      </RowGroup>
      <Text variant="muted">Change its schedule in Mesa on your Mac.</Text>
    </>
  );
}
