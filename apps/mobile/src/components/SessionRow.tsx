import { agentLabel, type PhoneRow, shortAgo } from '@mesa/core/phone';
import type { ReactNode } from 'react';
import { Pressable, View } from 'react-native';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { AgentMark } from './AgentMark';
import type { RowAction } from './SwipeRow';

/** What a row says about its state: a dot's colour, and words in a text colour where they add something. */
export type StateLook = { color: string; words?: string; tone?: string };

/**
 * One session in a card group, tinted green while unread as the desktop's card: its agent's mark
 * with its state on it, its title (bold while unread), where it runs and its state in words, and
 * what it asks while waiting; how long it has been in that state, or `trailing`, a control of
 * its own, in its place. The caller gives the words, so this row knows no domain rules.
 */
export function SessionRow({
  row,
  title,
  details,
  look,
  now,
  onPress,
  actions,
  trailing,
}: {
  row: PhoneRow;
  title: string;
  /** Short facts under the title, such as its project; only the first is cut when they do not fit. */
  details: string[];
  look: StateLook;
  now: number;
  onPress: () => void;
  /** VoiceOver's actions for the row, as the swipe offers them. */
  actions: (RowAction & { name: string })[];
  trailing?: ReactNode;
}) {
  return (
    // The unread tint sits over the card's colour, so the row stays opaque over its swipe actions.
    <View className="bg-card">
      <View className={cn('flex-row items-center', row.unread && 'bg-state-unread/15')}>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={[
            title,
            row.agent && agentLabel(row.agent),
            ...details,
            look.words,
            row.unread && 'unread',
            row.ask,
          ]
            .filter(Boolean)
            .join(', ')}
          accessibilityActions={actions.map(({ name, label }) => ({ name, label }))}
          onAccessibilityAction={(event) =>
            actions.find((a) => a.name === event.nativeEvent.actionName)?.run()
          }
          onPress={onPress}
          className="min-h-16 flex-1 flex-row items-center gap-3 px-4 py-2.5 active:bg-accent"
        >
          <AgentMark agent={row.agent} terminal={row.terminal} stateColor={look.color} />
          <View className="flex-1 gap-0.5">
            <Text numberOfLines={1} className={row.unread ? 'font-semibold' : 'font-medium'}>
              {title}
            </Text>
            <View className="flex-row gap-2.5">
              {details.map((detail, index) => (
                <Text
                  key={detail}
                  numberOfLines={1}
                  variant="muted"
                  className={index ? undefined : 'shrink'}
                >
                  {detail}
                </Text>
              ))}
              {look.words ? (
                <Text numberOfLines={1} variant="muted" className={look.tone}>
                  {look.words}
                </Text>
              ) : null}
            </View>
            {row.ask ? (
              <Text numberOfLines={1} className="font-mono text-xs text-muted-foreground">
                {row.ask}
              </Text>
            ) : null}
          </View>
          {trailing ? null : <Text variant="muted">{shortAgo(row.since, now)}</Text>}
        </Pressable>
        {trailing}
      </View>
    </View>
  );
}
