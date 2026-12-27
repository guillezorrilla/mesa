import { relativeAgo } from '@mesa/core/phone';
import { View } from 'react-native';
import { BottomSheet } from '@/components/BottomSheet';
import { CardGroup } from '@/components/CardGroup';
import { ListRow } from '@/components/ListRow';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import type { ChatItem } from '../chatItems';
import { recentTurns } from './turns';

/** A thumb-sized alternative to the desktop turn rail. */
export function TurnSheet({
  items,
  now,
  visit,
  older,
  close,
}: {
  items: ChatItem[];
  now: number;
  visit: (index: number) => void;
  older?: () => void;
  close: () => void;
}) {
  const turns = recentTurns(items);
  return (
    <BottomSheet title="Jump to a turn" open onClose={close}>
      <View className="gap-3 px-3">
        {turns.length ? (
          <CardGroup>
            {turns.map(({ index, key, prompt, reply, at }) => (
              <ListRow
                key={key}
                title={prompt}
                accessibilityLabel={[prompt, reply].filter(Boolean).join(', ')}
                onPress={() => {
                  close();
                  visit(index);
                }}
              >
                <View className="flex-row items-center gap-2">
                  <Text variant="muted" numberOfLines={1} className="flex-1">
                    {reply || 'No reply yet'}
                  </Text>
                  {at ? (
                    <Text className="text-xs text-muted-foreground">{relativeAgo(at, now)}</Text>
                  ) : null}
                </View>
              </ListRow>
            ))}
          </CardGroup>
        ) : (
          <Text variant="muted" className="p-4 text-center">
            No prompts in recent messages.
          </Text>
        )}
        {older ? (
          <Button variant="secondary" onPress={older}>
            <Text>Load earlier turns</Text>
          </Button>
        ) : null}
      </View>
    </BottomSheet>
  );
}
