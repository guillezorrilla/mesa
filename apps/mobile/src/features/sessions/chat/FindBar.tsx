import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronUp from 'lucide-react-native/icons/chevron-up';
import Pin from 'lucide-react-native/icons/pin';
import { useState } from 'react';
import { Keyboard, Pressable, View } from 'react-native';
import { RoundButton } from '@/components/RoundButton';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import type { ChatItem } from '../chatItems';
import { HistorySheet } from './HistorySheet';
import { matches } from './messageText';

export function FindBar({
  items,
  fullChatId,
  pinned,
  selected,
  visit,
  older,
}: {
  items: ChatItem[];
  fullChatId?: string;
  selected?: string;
  pinned: (key: string) => boolean;
  visit: (index?: number) => void;
  older?: () => void;
}) {
  const [query, setQuery] = useState('');
  const [only, setOnly] = useState(false);
  const [full, setFull] = useState(false);
  const term = query.trim();
  const showFull = fullChatId && !only && term.length > 0;
  const hits = matches(items, query, pinned, only);
  const at = hits.findIndex((hit) => items[hit.index]?.key === selected);
  function move(n: number) {
    const hit = hits[n];
    if (!hit) return;
    visit(hit.index);
  }
  function change(text: string, pins: boolean) {
    setQuery(text);
    setOnly(pins);
    const hit = matches(items, text, pinned, pins).at(-1);
    visit(hit?.index);
    if (older && (text.trim() || pins)) older();
  }
  return (
    <View className="gap-1.5 border-b border-border bg-card px-3 py-2">
      <View className="flex-row items-center gap-2">
        <Input
          autoFocus
          clearButtonMode="while-editing"
          autoCorrect={false}
          autoCapitalize="none"
          value={query}
          onChangeText={(text) => change(text, only)}
          accessibilityLabel="Find in chat"
          placeholder="Find in chat"
          returnKeyType="search"
          onSubmitEditing={() => move((at + 1) % hits.length)}
          className="flex-1 rounded-xl bg-secondary"
        />
        <RoundButton
          icon={Pin}
          label="Pinned messages only"
          selected={only}
          onPress={() => change(query, !only)}
        />
        <RoundButton
          icon={ChevronUp}
          label="Previous match"
          disabled={!hits.length}
          onPress={() => move(at <= 0 ? hits.length - 1 : at - 1)}
        />
        <RoundButton
          icon={ChevronDown}
          label="Next match"
          disabled={!hits.length}
          onPress={() => move((at + 1) % hits.length)}
        />
      </View>
      <View className="flex-row items-center gap-1.5">
        <Text
          numberOfLines={2}
          accessibilityLiveRegion="polite"
          className="flex-1 text-xs text-muted-foreground"
        >
          {hits.length
            ? `${at >= 0 ? `${at + 1} of ` : ''}${hits.length}   ${hits[at]?.preview ?? 'Tap an arrow to jump'}`
            : only || query.trim()
              ? 'No recent matches'
              : 'Search recent messages and work, or show pins'}
        </Text>
        {showFull ? (
          term.length > 200 ? (
            <Text className="text-xs text-muted-foreground">Full chat: 200 characters max</Text>
          ) : (
            <Pressable
              className="min-h-11 justify-center px-1 active:opacity-60"
              accessibilityRole="button"
              onPress={() => {
                Keyboard.dismiss();
                setFull(true);
              }}
            >
              <Text className="text-sm font-medium text-state-working">Search full chat</Text>
            </Pressable>
          )
        ) : null}
      </View>
      {full && fullChatId ? (
        <HistorySheet key={term} id={fullChatId} query={term} close={() => setFull(false)} />
      ) : null}
    </View>
  );
}
