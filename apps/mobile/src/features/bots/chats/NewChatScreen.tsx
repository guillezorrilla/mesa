import { botLabel } from '@mesa/core/phone';
import { router, Stack, useNavigation } from 'expo-router';
import { View } from 'react-native';
import { FormField } from '@/components/FormField';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Text } from '@/components/ui/text';
import { SLOW_MS } from '../../mac/slowCall';
import { useMac } from '../../mac/useMac';
import { SaidNote } from '../say/SaidNote';
import { useSay } from '../say/useSay';

/** A chat with a bot, started by its first message: its first one, its Home, or a `separate` one. */
export function NewChatScreen({
  bot,
  name,
  mac,
  separate,
}: {
  bot: string;
  name: string;
  mac: string;
  separate: boolean;
}) {
  const link = useMac();
  const navigation = useNavigation();
  const say = useSay(
    `bot:${bot}`,
    ({ text, key, yes }) =>
      link.call(
        { method: 'bot-start', bot, text, separate, key, ...(yes ? { yes } : {}) },
        SLOW_MS,
      ),
    ({ status, session }) => {
      // The person may have gone on to another screen while it started.
      if (status === 'started' && session && navigation.isFocused())
        router.replace({ pathname: '/agents/[id]', params: { id: session, mac } });
    },
  );
  const label = botLabel(name);
  return (
    <KeyboardScreen
      bar={
        <View className="gap-3 bg-background px-4 py-3">
          <SaidNote outcome={say.outcome} mac={mac} onSendAnyway={() => say.say({ yes: true })} />
          <Button
            className="rounded-full"
            disabled={!say.draft.trim() || say.pending}
            onPress={() => say.say()}
          >
            <Text>{say.pending ? 'Starting...' : 'Start chat'}</Text>
          </Button>
        </View>
      }
    >
      <Stack.Screen options={{ title: 'New chat' }} />
      <Screen>
        <FormField
          label={`Message to ${label}`}
          hint={
            separate
              ? 'A chat of its own for one job, beside its Home chat.'
              : 'Your first chat with it. It can take a minute to start.'
          }
        >
          <Input
            multiline
            autoFocus
            value={say.draft}
            onChangeText={say.setDraft}
            editable={!say.pending}
            maxLength={20_000}
            accessibilityLabel={`Message to ${label}`}
            className="min-h-32"
            style={{ textAlignVertical: 'top' }}
          />
        </FormField>
      </Screen>
    </KeyboardScreen>
  );
}
