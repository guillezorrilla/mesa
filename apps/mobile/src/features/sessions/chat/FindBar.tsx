import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronUp from 'lucide-react-native/icons/chevron-up';
import Pin from 'lucide-react-native/icons/pin';
import { useState } from 'react';
import { View } from 'react-native';
import { RoundButton } from '@/components/RoundButton';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import type { ChatItem } from '../chatItems';
import { matches } from './messageText';

export function FindBar({
  items,
  pinned,
  visit,
  older,
}: {
  items: ChatItem[];
  pinned: (key: string) => boolean;
  visit: (index?: number) => void;
  older?: () => void;
}) {
  const [query, setQuery] = useState('');
  const [only, setOnly] = useState(false);
  const [selected, setSelected] = useState<string>();
  const hits = matches(items, query, pinned, only);
  const at = hits.findIndex((hit) => items[hit.index]?.key === selected);
  function move(n: number) {
    const hit = hits[n];
    if (!hit) return;
    setSelected(items[hit.index]?.key);
    visit(hit.index);
  }
  function change(text: string, pins: boolean) {
    setQuery(text);
    setOnly(pins);
    const hit = matches(items, text, pinned, pins).at(-1);
    setSelected(hit ? items[hit.index]?.key : undefined);
    visit(hit?.index);
    if (older && (text.trim() || pins)) older();
  }
  return (
    <View className="gap-1.5 border-b border-border bg-card px-3 py-2">
      <View className="flex-row items-center gap-2">
        <Input
          autoFocus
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
      <Text
        numberOfLines={1}
        accessibilityLiveRegion="polite"
        className="text-xs text-muted-foreground"
      >
        {hits.length
          ? `${at >= 0 ? `${at + 1} of ` : ''}${hits.length}   ${hits[at]?.preview ?? 'Tap an arrow to jump'}`
          : only || query.trim()
            ? 'No matches in loaded messages'
            : 'Search messages and work, or show pins'}
      </Text>
    </View>
  );
}
