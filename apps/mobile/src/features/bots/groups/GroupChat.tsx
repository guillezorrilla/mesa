import {
  botLabel,
  type GroupRow,
  groupRows,
  listed,
  type PhoneGroup,
  shortAgo,
} from '@mesa/core/phone';
import Users from 'lucide-react-native/icons/users';
import { FlatList, View } from 'react-native';
import { EmptyState } from '@/components/EmptyState';
import { Markdown } from '@/components/markdown/Markdown';
import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { JumpButton } from '../../sessions/JumpButton';
import { useTailFollow } from '../../sessions/useTailFollow';
import { YouBubble } from '../../sessions/YouBubble';

/** What was said in a group, oldest first, on its latest until the person scrolls up. */
export function GroupChat({ group }: { group: PhoneGroup }) {
  const now = useNow();
  const rows = groupRows({ messages: group.messages, activity: [] });
  const tail = useTailFollow<GroupRow>(
    rows.map(({ id }) => id),
    () => undefined,
  );
  return (
    <View className="flex-1">
      <FlatList
        ref={tail.list}
        data={rows}
        keyExtractor={({ id }) => id}
        renderItem={({ item }) => <Row row={item} now={now} />}
        ListHeaderComponent={
          group.more ? (
            <Text variant="muted" className="px-4 pt-4 text-center">
              Older messages are on your Mac.
            </Text>
          ) : undefined
        }
        ListEmptyComponent={
          <EmptyState
            icon={Users}
            title="Nothing said yet"
            line="Write to the group below. Its bots answer here."
          />
        }
        initialNumToRender={rows.length}
        contentContainerClassName="grow justify-end pb-4"
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="interactive"
        {...tail.props}
      />
      {tail.away ? (
        <View className="py-1">
          <JumpButton fresh={tail.fresh} onPress={tail.jump} />
        </View>
      ) : null}
    </View>
  );
}

function Row({ row, now }: { row: GroupRow; now: number }) {
  if (row.kind === 'entry') return null;
  if (row.kind === 'silent' || row.message.from === 'mesa')
    return (
      <Text variant="muted" className="px-4 pt-4">
        {row.kind === 'silent' ? row.text : row.message.text}
      </Text>
    );
  const { from, text, at, to, bot } = row.message;
  const ago = shortAgo(at, now);
  if (from === 'person')
    return (
      <View className="gap-1 px-4 pt-4">
        <YouBubble text={text} />
        <Text variant="muted" className="self-end text-xs">
          {[to?.length && `To ${listed(to)}`, ago].filter(Boolean).join(' · ')}
        </Text>
      </View>
    );
  return (
    <View className="gap-1.5 px-4 pt-4">
      <Text className="font-medium">
        {botLabel(bot ?? '')}
        <Text variant="muted" className="text-xs">{`  ${ago}`}</Text>
      </Text>
      <Markdown text={text} />
    </View>
  );
}
