import { botLabel, linkName, type PhoneBotItem } from '@mesa/core/phone';
import { router } from 'expo-router';
import ExternalLink from 'lucide-react-native/icons/external-link';
import MessageCircle from 'lucide-react-native/icons/message-circle';
import SquareTerminal from 'lucide-react-native/icons/square-terminal';
import { Linking, View } from 'react-native';
import { LinkRow } from '@/components/LinkRow';
import { Section } from '@/components/Section';
import { StateDot } from '@/components/StateDot';
import { Text } from '@/components/ui/text';
import { stateWords } from '../../sessions/sessionState';
import { itemTarget } from '../botRows';
import { ItemTimeline } from './ItemTimeline';
import { itemLook } from './itemLook';

/** What an item is, where it stands, what it hangs on, and all that happened to it. */
export function ItemBody({ item, mac }: { item: PhoneBotItem; mac: string }) {
  const { words, color } = itemLook(item);
  const open = (id: string) => router.push({ pathname: '/agents/[id]', params: { id, mac } });
  const prompt = item.needs.find(({ kind, session }) => kind === 'prompt' && session);
  const handed = item.needs.find(({ kind }) => kind === 'handed');
  const worker = item.workers.at(-1);
  return (
    <>
      <View className="gap-2">
        <Text selectable accessibilityRole="header" className="text-2xl font-semibold">
          {item.title}
        </Text>
        <View className="flex-row flex-wrap items-center gap-2">
          <StateDot color={color} />
          <Text variant="muted">
            {[words, item.bot && botLabel(item.bot)].filter(Boolean).join(' · ')}
          </Text>
        </View>
        {handed ? (
          <Text>{handed.text ? `Handed over to you: ${handed.text}` : 'Handed over to you.'}</Text>
        ) : null}
        {item.waiting ? <Text variant="muted">{item.waiting}</Text> : null}
        {item.group === 'closed' && item.reason ? <Text selectable>{item.reason}</Text> : null}
      </View>
      {prompt?.session ? (
        <LinkRow
          icon={SquareTerminal}
          title={prompt.text}
          line="Its worker waits on you. Answer it in its chat."
          onPress={() => open(prompt.session as string)}
        />
      ) : null}
      {item.doneMeans ? (
        <Section title="Done means">
          <Text selectable>{item.doneMeans}</Text>
        </Section>
      ) : null}
      {item.dependencies.length ? (
        <Section title="Waits on">
          {item.dependencies.map(({ id, number, title }) => (
            <Text
              key={id}
              accessibilityRole="link"
              className="py-1.5"
              onPress={() => router.push(itemTarget(mac, id))}
            >
              #{number} {title}
            </Text>
          ))}
        </Section>
      ) : null}
      {item.links.length || item.chat || (worker && !prompt) ? (
        <Section title="Links">
          {item.chat ? (
            <LinkRow
              icon={MessageCircle}
              title={item.chat.title}
              line="The chat it came from"
              onPress={() => item.chat && open(item.chat.session)}
            />
          ) : null}
          {worker && !prompt ? (
            <LinkRow
              icon={SquareTerminal}
              title={worker.name ?? 'Worker'}
              line={worker.state ? stateWords(worker.state) : 'Worked on it'}
              onPress={() => open(worker.id)}
            />
          ) : null}
          {item.links.map(({ url }) => (
            <LinkRow
              key={url}
              icon={ExternalLink}
              title={linkName(url)}
              line={url}
              onPress={() => Linking.openURL(url)}
            />
          ))}
        </Section>
      ) : null}
      <ItemTimeline activity={item.activity} earlier={item.earlier} />
    </>
  );
}
