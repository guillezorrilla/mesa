import { botLabel, type PhoneBot } from '@mesa/core/phone';
import { router, Stack } from 'expo-router';
import Bot from 'lucide-react-native/icons/bot';
import Brain from 'lucide-react-native/icons/brain';
import CalendarClock from 'lucide-react-native/icons/calendar-clock';
import MessageCircle from 'lucide-react-native/icons/message-circle';
import { View } from 'react-native';
import { BusyScreen } from '@/components/BusyScreen';
import { CardGroup } from '@/components/CardGroup';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { LinkRow } from '@/components/LinkRow';
import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { useOnFocus } from '@/lib/useOnFocus';
import { useAgentsContext } from '../sessions/agentsContext';
import { botTarget } from './botRows';
import { BotChats } from './chats/BotChats';
import { PauseRow } from './PauseRow';
import { TargetRow } from './TargetRow';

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
          {items.map((item) => (
            <TargetRow
              key={item.id}
              color={waiting ? 'bg-state-waiting' : 'bg-state-working'}
              title={item.title}
              detail={item.detail}
              target={botTarget(mac, item)}
            />
          ))}
        </CardGroup>
      </View>
    </View>
  );
}

/** Opens the bot's chats: its Home, or the form that starts it, and a separate one beside it. */
function ChatBar({
  bot,
  mac,
  acts,
  place,
}: {
  bot: PhoneBot;
  mac: string;
  acts: boolean;
  place: string;
}) {
  const home = botTarget(mac, { session: bot.home });
  const fresh = (separate: boolean) =>
    router.push({
      pathname: '/agents/bots/chat/[bot]',
      params: { bot: bot.id, name: bot.name, mac, ...(separate ? { separate: 'yes' } : {}) },
    });
  const held = !acts || bot.paused;
  const why = !acts
    ? `Update Mesa on ${place} to start this bot's chat here, or open it there first.`
    : 'Resume it to start its chat.';
  return (
    <View className="gap-2 px-4 py-3">
      {!home && held ? <Text variant="muted">{why}</Text> : null}
      <View className="flex-row gap-2">
        {home && acts ? (
          <Button variant="secondary" disabled={held} onPress={() => fresh(true)}>
            <Text>New chat</Text>
          </Button>
        ) : null}
        <Button
          className="flex-1"
          disabled={!home && held}
          onPress={() => (home ? router.push(home) : fresh(false))}
        >
          <Icon as={MessageCircle} className="size-5 text-primary-foreground" />
          <Text>{home ? 'Open chat' : 'Start chat'}</Text>
        </Button>
      </View>
    </View>
  );
}

/** Where its schedule, and its purpose with its memory, are read. */
function Pages({ bot, mac }: { bot: PhoneBot; mac: string }) {
  const params = { bot: bot.id, name: bot.name, mac };
  return (
    <View className="mx-3 gap-2 pt-4">
      <LinkRow
        icon={CalendarClock}
        title="Schedule"
        line={
          bot.paused ? 'Waits until you resume it.' : 'When it works by itself, and how that went.'
        }
        onPress={() => router.push({ pathname: '/agents/bots/schedule/[bot]', params })}
      />
      <LinkRow
        icon={Brain}
        title="Purpose and memory"
        line="What it is for, and what it knows."
        onPress={() => router.push({ pathname: '/agents/bots/memory/[bot]', params })}
      />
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
  const acts = Boolean(answer?.result?.acts);
  return (
    <KeyboardScreen bar={<ChatBar bot={bot} mac={mac} acts={acts} place={place.name} />}>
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
        {acts ? <PauseRow bot={bot} onDone={() => bots.refresh(mac)} /> : null}
        <Items items={bot.needs} mac={mac} waiting />
        <Items items={bot.inProgress} mac={mac} />
        {acts ? <BotChats bot={id} mac={mac} /> : null}
        {answer?.result?.groups ? <Pages bot={bot} mac={mac} /> : null}
        {acts && !answer?.result?.groups ? (
          <Text variant="muted" className="px-4 pt-4">
            Update Mesa on {place.name} to see its schedule and memory here.
          </Text>
        ) : null}
      </Screen>
    </KeyboardScreen>
  );
}
