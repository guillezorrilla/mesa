import { router } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';
import { CodeBlock } from '@/components/CodeBlock';
import { ErrorNote } from '@/components/ErrorNote';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { StepRun } from '../steps/StepRun';
import { MessageTools } from './chat/MessageTools';
import { messageText } from './chat/messageText';
import type { ChatItem } from './chatItems';
import { GroupLabel } from './GroupLabel';
import { ReplySegment } from './ReplySegment';
import { YouBubble } from './YouBubble';

export function MessageRow({
  id,
  item,
  now,
  agent,
  selected,
}: {
  id: string;
  item: ChatItem;
  now: number;
  agent?: string;
  selected: boolean;
}) {
  const [raw, setRaw] = useState(false);
  const { reply } = item;
  return (
    <View className={cn('gap-1.5 px-4', item.first ? 'pt-5' : 'pt-1.5', selected && 'bg-accent')}>
      {item.first ? <GroupLabel item={item} now={now} agent={agent} /> : null}
      {item.steps ? (
        <StepRun id={id} steps={item.steps} />
      ) : (
        <>
          {item.from === 'you' ? (
            <YouBubble text={messageText(item)} sending={item.sending} />
          ) : raw ? (
            <Text selectable className="font-mono text-sm leading-5">
              {messageText(item)}
            </Text>
          ) : (
            <View className="gap-3">
              {item.segments.map((segment, index) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: streamed segments are appended in order.
                <ReplySegment key={index} {...segment} />
              ))}
            </View>
          )}
          {item.commandOutput ? <CodeBlock code={item.commandOutput} /> : null}
          {item.footer?.error && item.footer.error.trim() !== messageText(item).trim() ? (
            <ErrorNote text={item.footer.error} />
          ) : null}
          {item.sending === undefined && !item.streaming ? (
            <MessageTools
              id={id}
              item={item}
              raw={raw}
              toggleRaw={() => setRaw(!raw)}
              onPassage={
                reply
                  ? () => router.push({ pathname: '/agents/quote', params: { id, reply } })
                  : undefined
              }
            />
          ) : null}
        </>
      )}
    </View>
  );
}
