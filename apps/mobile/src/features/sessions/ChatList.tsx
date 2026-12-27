import { type ReactElement, useState } from 'react';
import { FlatList, View } from 'react-native';
import { FindBar } from './chat/FindBar';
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
  agent?: string;
  older?: () => void;
  now: number;
  top: ReactElement;
  bottom: ReactElement;
  onTop: () => void;
}) {
  const { pinned } = usePins(id);
  const [target, setTarget] = useState<string>();
  if (!finding && target !== undefined) setTarget(undefined);
  const tail = useTailFollow<ChatItem>(
    items.map((item) => item.key),
    onTop,
  );
  return (
    <View className="flex-1 bg-background">
      {finding ? (
        <FindBar
          items={items}
          pinned={pinned}
          selected={target}
          older={older}
          visit={(index) => {
            setTarget(index === undefined ? undefined : items[index]?.key);
            if (index !== undefined) tail.visit(index);
          }}
        />
      ) : null}
      <FlatList
        ref={tail.list}
        data={items}
        keyExtractor={(item) => item.key}
        renderItem={({ item }) => (
          <MessageRow
            id={id}
            item={item}
            now={now}
            agent={agent}
            selected={finding && target === item.key}
          />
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
      />
      {tail.away ? <JumpButton fresh={tail.fresh} onPress={tail.jump} /> : null}
    </View>
  );
}
