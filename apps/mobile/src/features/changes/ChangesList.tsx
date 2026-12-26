import type { CallResult, ChangedFile } from '@mesa/core/phone';
import { use } from 'react';
import { FlatList, RefreshControl, View } from 'react-native';
import { CardSlice } from '@/components/CardSlice';
import { ErrorNote } from '@/components/ErrorNote';
import { Text } from '@/components/ui/text';
import type { MacRead } from '../mac/tryCall';
import { ChangedFileRow } from './ChangedFileRow';
import { changesSummary } from './changesSummary';
import { viewedKey } from './viewedKey';

/** A branch's changed files against its base, each opening its diff, pulled to read again. */
export function ChangesList({
  onOpen,
  answer,
  refreshing,
  onRefresh,
  seen,
  onToggleViewed,
}: {
  onOpen: (file: ChangedFile) => void;
  answer: Promise<MacRead<CallResult<'changes'>>>;
  refreshing: boolean;
  onRefresh: () => void;
  seen: ReadonlySet<string>;
  onToggleViewed: (key: string) => void;
}) {
  const { result, error } = use(answer);
  const files = result?.files ?? [];
  const viewed = files.filter((file) => seen.has(viewedKey(file))).length;
  return (
    <FlatList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      data={files}
      keyExtractor={(file) => file.path}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      ListHeaderComponent={
        <View className="gap-2 px-4 pb-2">
          {error ? <ErrorNote text={error} /> : null}
          {result ? <Text variant="muted">{changesSummary(result, viewed)}</Text> : null}
        </View>
      }
      ListEmptyComponent={
        result ? (
          <Text className="px-4 py-8 text-center text-muted-foreground">No changes yet.</Text>
        ) : undefined
      }
      renderItem={({ item, index }) => (
        <CardSlice first={index === 0} last={index === files.length - 1} className="mx-3">
          <ChangedFileRow
            file={item}
            viewed={seen.has(viewedKey(item))}
            onPress={() => onOpen(item)}
            onToggleViewed={() => onToggleViewed(viewedKey(item))}
          />
        </CardSlice>
      )}
    />
  );
}
