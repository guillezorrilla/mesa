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
type Cursor = Pick<Page, 'before' | 'offset'>;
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
  const [pages, setPages] = useState<Cursor[]>([]);
  const cursor = pages.at(-1);
  return (
    <BottomSheet title="Full chat" open onClose={close}>
      <View className="gap-3 px-3">
        <Text variant="muted" numberOfLines={2}>
          Matches for "{query}", newest first
        </Text>
        {cursor ? (
          <Button variant="secondary" onPress={() => setPages(pages.slice(0, -1))}>
            <Text>Newer matches</Text>
          </Button>
        ) : null}
        <HistoryPage
          key={pages.length}
          id={id}
          query={query}
          cursor={cursor}
          older={(cursor) => setPages([...pages, cursor])}
        />
      </View>
    </BottomSheet>
  );
}

function HistoryPage({
  id,
  query,
  cursor,
  older,
}: {
  id: string;
  query: string;
  cursor?: Cursor;
  older: (cursor: Cursor) => void;
}) {
  const { answer, again } = useMacRead(
    { method: 'chat-search', id, query, ...cursor },
    { timeoutMs: SLOW_MS },
  );
  return (
    <Suspense fallback={<BusyLine label="Searching on your Mac..." />}>
      <Results query={query} answer={answer} retry={again} older={older} />
    </Suspense>
  );
}

function Results({
  query,
  answer,
  retry,
  older,
}: {
  query: string;
  answer: Promise<MacRead<Page>>;
  retry: () => void;
  older: (cursor: Cursor) => void;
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
  const { before, offset } = result;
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
              <Passage text={hit.text} query={query} />
            </Text>
          </View>
        ))}
      </CardGroup>
      {before !== undefined ? (
        <Button variant="secondary" onPress={() => older({ before, offset })}>
          <Text>Older matches</Text>
        </Button>
      ) : null}
    </>
  );
}

function Passage({ text, query }: { text: string; query: string }) {
  const needle = query.toLowerCase();
  const at = text.toLowerCase().indexOf(needle);
  const match = text.slice(at, at + query.length);
  if (at < 0 || match.toLowerCase() !== needle) return text;
  return (
    <>
      {text.slice(0, at)}
      <Text className="bg-state-working/20 font-semibold">{match}</Text>
      {text.slice(at + match.length)}
    </>
  );
}
