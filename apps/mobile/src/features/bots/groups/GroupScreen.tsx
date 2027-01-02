import type { CallResult, PhoneGroup } from '@mesa/core/phone';
import { Stack } from 'expo-router';
import MessagesSquare from 'lucide-react-native/icons/messages-square';
import { Suspense, use, useState } from 'react';
import { View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Screen } from '@/components/Screen';
import { SheetPicker } from '@/components/SheetPicker';
import { useOnFocus } from '@/lib/useOnFocus';
import { useRepeatWhileActive } from '@/lib/useRepeatWhileActive';
import type { MacRead } from '../../mac/tryCall';
import { useMacRead } from '../../mac/useMacRead';
import { ReadError } from '../ReadError';
import { GroupBar } from './GroupBar';
import { GroupChat } from './GroupChat';
import { GroupDock } from './GroupDock';

/** A group of bots, `group` its id, in one of its chats. */
export function GroupScreen({ group, mac }: { group: string; mac: string }) {
  const [chat, setChat] = useState(group);
  return <Chat key={chat} chat={chat} mac={mac} onChat={setChat} />;
}

type Props = { chat: string; mac: string; onChat: (chat: string) => void };

function Chat(props: Props) {
  const { answer, again } = useMacRead({ method: 'bot-group', id: props.chat });
  useOnFocus(again);
  return (
    <Suspense fallback={<BusyScreen label="Reading the group..." />}>
      <Read {...props} read={answer} again={again} />
    </Suspense>
  );
}

function Read({
  read,
  again,
  ...props
}: Props & { read: Promise<MacRead<CallResult<'bot-group'>>>; again: () => void }) {
  const { result, error } = use(read);
  const busy = result?.members.some(({ state }) => state !== 'idle');
  useRepeatWhileActive(busy ? 5_000 : 15_000, again);
  return (
    <>
      {/* Its bots' bar stays under the title, so nothing may scroll behind that. */}
      <Stack.Screen options={{ title: result?.name ?? 'Group', headerTransparent: false }} />
      {result ? (
        <Group {...props} group={result} error={error} again={again} />
      ) : (
        <Screen>
          <ReadError text={error} again={again} />
        </Screen>
      )}
    </>
  );
}

function Group({
  group,
  error,
  again,
  mac,
  onChat,
}: Props & { group: PhoneGroup; error?: string; again: () => void }) {
  const chats = group.chats.map(({ id, title }) => ({ value: id, label: title ?? 'First chat' }));
  return (
    <KeyboardScreen bar={<GroupDock group={group} mac={mac} onChange={again} />}>
      <GroupBar group={group} mac={mac} onChange={again} />
      {chats.length > 1 ? (
        <View className="flex-row px-4 pt-3">
          <SheetPicker
            label="Chat"
            icon={MessagesSquare}
            choices={chats}
            value={group.chat}
            onChange={onChat}
          />
        </View>
      ) : null}
      {error ? (
        <View className="gap-2 p-4">
          <ReadError text={error} again={again} />
        </View>
      ) : null}
      <GroupChat group={group} />
    </KeyboardScreen>
  );
}
