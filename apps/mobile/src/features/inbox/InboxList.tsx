import type { CallResult, PhoneNotice } from '@mesa/core/phone';
import Inbox from 'lucide-react-native/icons/inbox';
import { type ReactNode, use } from 'react';
import { FlatList, RefreshControl, View } from 'react-native';
import { CardSlice } from '@/components/CardSlice';
import { EmptyState } from '@/components/EmptyState';
import { ErrorNote } from '@/components/ErrorNote';
import { SwipeRow } from '@/components/SwipeRow';
import { useNow } from '@/lib/useNow';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import type { MacRead } from '../mac/tryCall';
import { NoticeRow } from './NoticeRow';
import { newestFirst } from './newestFirst';

/**
 * The notices newest first under `header`, as a list pulled to refresh, an unread one swiped to
 * mark it read; a Mac that did not answer says why above them.
 */
export function InboxList({
  answer,
  header,
  refreshing,
  onRefresh,
  onOpen,
  onMarkRead,
}: {
  answer: Promise<MacRead<CallResult<'inbox'>>>;
  header: ReactNode;
  refreshing: boolean;
  onRefresh: () => void;
  onOpen: (notice: PhoneNotice) => void;
  onMarkRead: (notice: PhoneNotice) => void;
}) {
  const { result, error, keptAt } = use(answer);
  const now = useNow();
  const notices = newestFirst(result?.notices ?? []);
  return (
    <FlatList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      contentContainerClassName="pb-4"
      data={notices}
      keyExtractor={(notice) => notice.id}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      ListHeaderComponent={
        <>
          {header}
          {error ? (
            <View className="p-4">
              <ErrorNote text={error} />
            </View>
          ) : (
            <UpdatedLine at={keptAt} className="px-4 pb-2" />
          )}
        </>
      }
      ListEmptyComponent={
        result ? (
          <EmptyState
            icon={Inbox}
            title="Nothing in your Inbox"
            line="When a session needs you, a crew finishes or Mesa has news, it lands here."
          />
        ) : undefined
      }
      renderItem={({ item, index }) => (
        <CardSlice first={index === 0} last={index === notices.length - 1} className="mx-3">
          {item.read ? (
            <NoticeRow notice={item} now={now} onOpen={() => onOpen(item)} />
          ) : (
            <SwipeRow actions={[{ label: 'Mark read', run: () => onMarkRead(item) }]}>
              <NoticeRow
                notice={item}
                now={now}
                onOpen={() => onOpen(item)}
                onMarkRead={() => onMarkRead(item)}
              />
            </SwipeRow>
          )}
        </CardSlice>
      )}
    />
  );
}
