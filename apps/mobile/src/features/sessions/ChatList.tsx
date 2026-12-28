import { type ReactElement, useState } from 'react';
import { FlatList, View } from 'react-native';
import { FindBar } from './chat/FindBar';
import { TurnSheet } from './chat/TurnSheet';
import { usePins } from './chat/usePins';
import type { ChatItem } from './chatItems';
import { JumpButton } from './JumpButton';
import { MessageRow } from './MessageRow';
import { useTailFollow } from './useTailFollow';

/**
 * A session's conversation as one native list, oldest at the top and the latest at the bottom:
 * it opens there and stays there as messages arrive, unless the person scrolled up, when a button
 * jumps back and counts what arrived; scrolling to the top asks for older ones (`onTop`).
 */
export function ChatList({
  id,
  items,
  finding,
  closeTurns,
  chatSearch,
  agent,
  older,
  now,
  top,
  bottom,
  onTop,
}: {
  id: string;
  items: ChatItem[];
  finding: boolean;
  closeTurns?: () => void;
  chatSearch?: boolean;
  agent?: string;
  older?: () => void;
  now: number;
  top: ReactElement;
  bottom: ReactElement;
  onTop: () => void;
}) {
  const { pinned } = usePins(id);
  const [selection, setSelection] = useState<{ key: string; finding: boolean }>();
  if (selection && selection.finding !== finding) setSelection(undefined);
  const target = selection?.key;

  const tail = useTailFollow<ChatItem>(
    items.map((item) => item.key),
    onTop,
  );
  const visit = (index?: number) => {
    const key = index === undefined ? undefined : items[index]?.key;
    setSelection(key ? { key, finding } : undefined);
    if (index !== undefined) tail.visit(index);
  };
  return (
    <View className="flex-1 bg-background">
      {closeTurns ? (
        <TurnSheet items={items} now={now} visit={visit} older={older} close={closeTurns} />
      ) : null}
      {finding ? (
        <FindBar
          fullChatId={chatSearch ? id : undefined}
          items={items}
          pinned={pinned}
          selected={target}
          older={older}
          visit={visit}
        />
      ) : null}
      <FlatList
        ref={tail.list}
        data={items}
        keyExtractor={(item) => item.key}
        renderItem={({ item }) => (
          <MessageRow id={id} item={item} now={now} agent={agent} selected={target === item.key} />
        )}
        onScrollToIndexFailed={({ index, averageItemLength }) =>
          tail.list.current?.scrollToOffset({ offset: averageItemLength * index, animated: false })
        }
        ListHeaderComponent={top}
        ListFooterComponent={bottom}
        // Away from the bottom, the first message shown holds still as older ones arrive above
        // it (the header is the list's first child). At the bottom the follower pins the end
        // alone: the two corrections would fight as the oldest reply leaves the top.
        maintainVisibleContentPosition={tail.away ? { minIndexForVisible: 1 } : undefined}
        // ponytail: every message rendered at once (the Mac sends at most 20 replies and their
        // prompts), so the end exists to pin to; window it if pages ever grow past that.
        initialNumToRender={items.length}
        // A short conversation sits on the reply bar, as in a messages app.
        contentContainerClassName="grow justify-end"
        contentInsetAdjustmentBehavior="automatic"
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="interactive"
        {...tail.props}
        onScrollBeginDrag={() => {
          if (!finding) setSelection(undefined);
          tail.props.onScrollBeginDrag();
        }}
      />
      {tail.away ? (
        <View className="py-1">
          <JumpButton
            fresh={tail.fresh}
            onPress={() => {
              setSelection(undefined);
              tail.jump();
            }}
          />
        </View>
      ) : null}
    </View>
  );
}
