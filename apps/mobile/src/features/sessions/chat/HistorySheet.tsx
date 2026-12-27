import type { CallResult } from '@mesa/core/phone';
import { Suspense, use, useState } from 'react';
import { View } from 'react-native';
import { BottomSheet } from '@/components/BottomSheet';
import { BusyLine } from '@/components/BusyLine';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { SLOW_MS } from '../../mac/slowCall';
import type { MacRead } from '../../mac/tryCall';
import { useMacRead } from '../../mac/useMacRead';

type Page = CallResult<'chat-search'>;
const authors = { you: 'You', agent: 'Agent', steps: 'Work', command: 'Command' };

/** Only an explicit search reads the full history. Remount per page so it opens at the top. */
export function HistorySheet({
  id,
  query,
  close,
}: {
  id: string;
  query: string;
  close: () => void;
}) {
  const [pages, setPages] = useState<number[]>([]);
  const before = pages.at(-1);
  return (
    <BottomSheet title="Full chat" open onClose={close}>
      <View className="gap-3 px-3">
        <Text variant="muted" numberOfLines={2}>
          Matches for "{query}", newest first
        </Text>
        {before !== undefined ? (
          <Button variant="secondary" onPress={() => setPages(pages.slice(0, -1))}>
            <Text>Newer matches</Text>
          </Button>
        ) : null}
        <HistoryPage
          key={before ?? 'latest'}
          id={id}
          query={query}
          before={before}
          older={(cursor) => setPages([...pages, cursor])}
        />
      </View>
    </BottomSheet>
  );
}

function HistoryPage({
  id,
  query,
  before,
  older,
}: {
  id: string;
  query: string;
  before?: number;
  older: (cursor: number) => void;
}) {
  const { answer, again } = useMacRead(
    { method: 'chat-search', id, query, before },
    { timeoutMs: SLOW_MS },
  );
  return (
    <Suspense fallback={<BusyLine label="Searching on your Mac..." />}>
      <Results answer={answer} retry={again} older={older} />
    </Suspense>
  );
}

function Results({
  answer,
  retry,
  older,
}: {
  answer: Promise<MacRead<Page>>;
  retry: () => void;
  older: (cursor: number) => void;
}) {
  const { result, error } = use(answer);
  if (!result)
    return (
      <>
        <ErrorNote text={error || 'Could not search this chat.'} />
        <Button variant="secondary" onPress={retry}>
          <Text>Try again</Text>
        </Button>
      </>
    );
  if (!result.hits.length)
    return <Text className="py-5 text-center">No matches in this chat.</Text>;
  const { before } = result;
  return (
    <>
      <CardGroup>
        {result.hits.map((hit, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: immutable page of passages with no per-row state.
          <View key={index} className="gap-1.5 p-4">
            <View className="flex-row flex-wrap items-center gap-2">
              <Text className="font-medium text-sm">{authors[hit.from]}</Text>
              {hit.at ? (
                <Text variant="muted" className="text-xs">
                  {new Date(hit.at).toLocaleString()}
                </Text>
              ) : null}
              {hit.clipped ? (
                <Text variant="muted" className="text-xs">
                  Excerpt
                </Text>
              ) : null}
            </View>
            <Text selectable className="leading-6">
              {hit.text}
            </Text>
          </View>
        ))}
      </CardGroup>
      {before !== undefined ? (
        <Button variant="secondary" onPress={() => older(before)}>
          <Text>Older matches</Text>
        </Button>
      ) : null}
    </>
  );
}
