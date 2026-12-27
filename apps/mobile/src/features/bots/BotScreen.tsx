import { botLabel, type PhoneBot } from '@mesa/core/phone';
import { router, Stack } from 'expo-router';
import Bot from 'lucide-react-native/icons/bot';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import MessageCircle from 'lucide-react-native/icons/message-circle';
import { Pressable, View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Screen } from '@/components/Screen';
import { StateDot } from '@/components/StateDot';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { useOnFocus } from '@/lib/useOnFocus';
import { useAgentsContext } from '../sessions/agentsContext';
import { botTarget } from './botRows';

function Items({
  items,
  mac,
  waiting = false,
}: {
  items: PhoneBot['needs'];
  mac: string;
  waiting?: boolean;
}) {
  return (
    <View>
      <GroupHeader title={waiting ? 'Needs you' : 'In progress'} count={items.length} />
      <View className="mx-3">
        {!items.length ? (
          <Text variant="muted" className="px-1">
            Nothing right now.
          </Text>
        ) : null}
        <CardGroup>
          {items.map((item) => {
            const target = botTarget(mac, item);
            return (
              <Pressable
                key={item.id}
                disabled={!target}
                accessibilityRole={target ? 'button' : 'text'}
                onPress={() => target && router.push(target)}
                className="min-h-14 flex-row items-center gap-3 px-4 py-3 focus:outline-2 focus:outline-ring active:bg-accent disabled:bg-muted"
              >
                <StateDot color={waiting ? 'bg-state-waiting' : 'bg-state-working'} />
                <View className="flex-1 gap-0.5">
                  <Text>{item.title}</Text>
                  {item.detail ? <Text variant="muted">{item.detail}</Text> : null}
                </View>
                {target ? (
                  <Icon as={ChevronRight} className="size-4 text-muted-foreground" />
                ) : null}
              </Pressable>
            );
          })}
        </CardGroup>
      </View>
    </View>
  );
}

/** Home stays on its own Mac, including after a gate or Chat returns. */
export function BotScreen({ id, mac }: { id: string; mac: string }) {
  const { bots, macs } = useAgentsContext();
  useOnFocus(() => bots.refresh(mac));
  const place = macs.find((m) => m.id === mac);
  const answer = bots.answers[mac];
  if (place && !answer) return <BusyScreen label="Asking your Mac..." />;
  const bot = place && answer?.result?.bots.find((row) => row.id === id);
  if (!bot)
    return (
      <Screen>
        <Stack.Screen options={{ title: 'Bot' }} />
        <ErrorNote text={answer?.error ?? 'This bot is no longer available.'} />
        {place ? (
          <Button onPress={() => bots.refresh(mac)}>
            <Text>Try again</Text>
          </Button>
        ) : null}
      </Screen>
    );
  const chat = botTarget(mac, { session: bot.home });
  return (
    <KeyboardScreen
      bar={
        <View className="gap-2 px-4 py-3">
          {!chat ? <Text variant="muted">Open this bot's chat on your Mac first.</Text> : null}
          <Button disabled={!chat} onPress={() => chat && router.push(chat)}>
            <Icon as={MessageCircle} className="size-5 text-primary-foreground" />
            <Text>Open chat</Text>
          </Button>
        </View>
      }
    >
      <Stack.Screen options={{ title: botLabel(bot.name) }} />
      <Screen className="gap-0 px-0">
        {answer?.error ? <ErrorNote text={answer.error} /> : null}
        {bot.purpose || macs.length > 1 ? (
          <View className="flex-row items-center gap-3 px-4">
            <Icon as={Bot} className="size-6 text-muted-foreground" />
            <View className="flex-1">
              {macs.length > 1 ? <Text variant="muted">{place.name}</Text> : null}
              {bot.purpose ? <Text>{bot.purpose}</Text> : null}
            </View>
          </View>
        ) : null}
        <Items items={bot.needs} mac={mac} waiting />
        <Items items={bot.inProgress} mac={mac} />
      </Screen>
    </KeyboardScreen>
  );
}
