import { botLabel, EVERYONE, namedIn, type PhoneGroup } from '@mesa/core/phone';
import { useState } from 'react';
import { ScrollView, View } from 'react-native';
import { ChoiceChips } from '@/components/ChoiceChips';
import { Text } from '@/components/ui/text';
import { SLOW_MS } from '../../mac/slowCall';
import { useMac } from '../../mac/useMac';
import { SaidNote } from '../say/SaidNote';
import { SayBar } from '../say/SayBar';
import { useSay } from '../say/useSay';
import { usualTo } from './groupLook';

/** Words to a group: whom they are for, the one its replies setting says until another is picked. */
export function GroupDock({
  group,
  mac,
  onChange,
}: {
  group: PhoneGroup;
  mac: string;
  onChange: () => void;
}) {
  const link = useMac();
  const [picked, setPicked] = useState<string>();
  const names = group.members.map(({ name }) => name);
  const to = picked && (picked === EVERYONE || names.includes(picked)) ? picked : usualTo(group);
  // Who is named in the words, as on the Mac, comes before who is picked.
  const named = (text: string) => namedIn(text, { members: names });
  const whom = (text: string) => named(text).join(',') || to;
  const say = useSay(
    `group:${group.chat}`,
    ({ text, key }) =>
      link.call({ method: 'bot-group-post', id: group.chat, text, to: whom(text), key }, SLOW_MS),
    onChange,
    whom,
  );
  if (!names.length)
    return (
      <Text variant="muted" className="px-4 py-3">
        No bots left in this group.
      </Text>
    );
  const choices = [EVERYONE, ...names].map(
    (name) => [name, name === EVERYONE ? 'Everyone' : botLabel(name)] as const,
  );
  return (
    <View className="gap-2 border-t border-border bg-background px-3 py-2">
      <SaidNote outcome={say.outcome} mac={mac} onSendAnyway={() => say.say({ yes: true })} />
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        keyboardShouldPersistTaps="handled"
      >
        <ChoiceChips
          label="Who answers"
          choices={choices}
          value={named(say.draft).length ? named(say.draft) : to}
          disabled={named(say.draft).length > 0}
          onChange={setPicked}
        />
      </ScrollView>
      <SayBar say={say} label={`Message ${group.name}`} max={8_000} />
    </View>
  );
}
