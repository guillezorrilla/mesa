import {
  botLabel,
  type CallResult,
  lineDay,
  type PhoneBotMemory,
  type PhoneMemoryLine,
  upkeepFailure,
  upkeepWords,
} from '@mesa/core/phone';
import { Stack } from 'expo-router';
import { Suspense, use, useState } from 'react';
import { View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { Markdown } from '@/components/markdown/Markdown';
import { Screen } from '@/components/Screen';
import { Section } from '@/components/Section';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { useOnFocus } from '@/lib/useOnFocus';
import type { MacRead } from '../../mac/tryCall';
import { useMacRead } from '../../mac/useMacRead';
import { ReadError } from '../ReadError';
import { RowGroup } from '../RowGroup';

/** What a bot is for and what it remembers, to read: both are changed on the Mac. */
export function MemoryScreen({ bot, name }: { bot: string; name: string }) {
  const { answer, again } = useMacRead({ method: 'bot-memory', bot });
  useOnFocus(again);
  return (
    <>
      <Stack.Screen options={{ title: `${botLabel(name)}'s memory` }} />
      <Suspense fallback={<BusyScreen label="Reading its memory..." />}>
        <Read read={answer} again={again} name={botLabel(name)} />
      </Suspense>
    </>
  );
}

function Read({
  read,
  again,
  name,
}: {
  read: Promise<MacRead<CallResult<'bot-memory'>>>;
  again: () => void;
  name: string;
}) {
  const { result, error } = use(read);
  return (
    <Screen className="gap-6">
      {error || !result ? <ReadError text={error} again={again} /> : null}
      {result ? <Memory memory={result} name={name} /> : null}
    </Screen>
  );
}

const UPKEEP: Record<string, string> = { nightly: 'Every night', weekly: 'Every week' };

function Memory({ memory, name }: { memory: PhoneBotMemory; name: string }) {
  const now = useNow();
  const { purpose, leftOut, upkeep } = memory;
  const failure = upkeepFailure(upkeep, now);
  const lines = [...memory.lines].reverse();
  const fit = lines.filter((line) => line.fits);
  return (
    <>
      <Section title="Purpose">
        {purpose ? <Markdown text={purpose} /> : <Text variant="muted">None written yet.</Text>}
      </Section>
      <RowGroup
        title="What it knows"
        line={
          !lines.length
            ? 'Nothing yet. It saves a line when you correct it or tell it what you prefer.'
            : leftOut
              ? `${name} starts each conversation with the newest ${fit.length} of its ${lines.length} lines.`
              : `${name} starts each conversation with these lines.`
        }
      >
        {fit.map((line) => (
          <Line key={line.number} line={line} />
        ))}
      </RowGroup>
      {leftOut ? (
        <RowGroup
          title="Lines that do not fit"
          line={
            leftOut === 1
              ? 'The oldest line no longer fits, so new conversations start without it.'
              : `The ${leftOut} oldest lines no longer fit, so new conversations start without them.`
          }
        >
          {lines
            .filter((line) => !line.fits)
            .map((line) => (
              <Line key={line.number} line={line} />
            ))}
        </RowGroup>
      ) : null}
      <Section title="Tidy up">
        {failure ? <ErrorNote text={failure} /> : null}
        <Text variant="muted">
          {[`${UPKEEP[upkeep.every] ?? 'Off'}.`, upkeepWords(memory, now)]
            .filter(Boolean)
            .join(' ')}
        </Text>
      </Section>
      {memory.archived.length ? <Archived memory={memory} /> : null}
      <Text variant="muted">Change its purpose and memory in Mesa on your Mac.</Text>
    </>
  );
}

function Archived({ memory: { archived, earlier } }: { memory: PhoneBotMemory }) {
  const [open, setOpen] = useState(false);
  return (
    <View className="-mx-4">
      <GroupHeader
        title="Archived"
        count={archived.length + earlier}
        open={open}
        onToggle={() => setOpen(!open)}
      />
      {open ? (
        <View className="gap-2 px-4">
          <CardGroup>
            {[...archived].reverse().map((line, at) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: two lines may say the same, and none changes place
              <Line key={at} line={line} became={line.became} />
            ))}
          </CardGroup>
          {earlier ? <Text variant="muted">{earlier} older lines are on your Mac.</Text> : null}
        </View>
      ) : null}
    </View>
  );
}

function Line({ line, became }: { line: PhoneMemoryLine; became?: string }) {
  const under = [line.date && lineDay(line.date), became].filter(Boolean).join(', ');
  return (
    <View accessible className="gap-0.5 px-4 py-3">
      <Text selectable>{line.text}</Text>
      {line.more ? <Text variant="muted">{line.more.trim()}</Text> : null}
      {under ? <Text variant="muted">{under}</Text> : null}
    </View>
  );
}
