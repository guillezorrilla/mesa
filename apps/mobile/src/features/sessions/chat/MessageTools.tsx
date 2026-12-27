import * as Clipboard from 'expo-clipboard';
import Check from 'lucide-react-native/icons/check';
import Code from 'lucide-react-native/icons/code';
import Copy from 'lucide-react-native/icons/copy';
import MessageSquareQuote from 'lucide-react-native/icons/message-square-quote';
import Pin from 'lucide-react-native/icons/pin';
import { useState } from 'react';
import { Alert, Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { appendDraft } from '../../compose/drafts';
import type { ChatItem } from '../chatItems';
import { footerText, messageText } from './messageText';
import { usePins } from './usePins';

export function MessageTools({
  id,
  item,
  raw,
  toggleRaw,
  onPassage,
}: {
  id: string;
  item: ChatItem;
  raw: boolean;
  toggleRaw: () => void;
  onPassage?: () => void;
}) {
  const { pinned, toggle } = usePins(id);
  const text = messageText(item);
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      setCopied(await Clipboard.setStringAsync(text));
    } catch {
      Alert.alert('Could not copy the message');
    }
  };
  const pin = pinned(item.key);
  const actions = [
    {
      label: copied ? 'Copied' : 'Copy Markdown',
      icon: copied ? Check : Copy,
      press: copy,
      active: copied,
    },
    ...(item.from === 'agent'
      ? [
          {
            label: raw ? 'Show formatted reply' : 'Show Markdown',
            icon: Code,
            press: toggleRaw,
            active: raw,
          },
        ]
      : []),
    {
      label: 'Quote in draft',
      icon: MessageSquareQuote,
      press: () => appendDraft(id, `${text.replace(/^/gm, '> ')}\n\n`),
      more: onPassage,
    },
    {
      label: pin ? 'Unpin message' : 'Pin message',
      icon: Pin,
      press: () => toggle(item.key),
      active: pin,
    },
  ];
  return (
    <View className={cn('flex-row flex-wrap items-center', item.from === 'you' && 'justify-end')}>
      {actions.map((action) => (
        <Pressable
          key={action.label}
          accessibilityRole="button"
          accessibilityLabel={action.label}
          accessibilityHint={action.more ? 'Hold to quote selected lines' : undefined}
          onPress={action.press}
          onLongPress={action.more}
          className="size-10 items-center justify-center rounded-full active:bg-secondary"
        >
          <Icon
            as={action.icon}
            className={cn('size-4', action.active ? 'text-primary' : 'text-muted-foreground')}
          />
        </Pressable>
      ))}
      {item.footer ? (
        <Text className="ml-1 flex-1 text-right text-xs text-muted-foreground">
          {footerText(item)}
        </Text>
      ) : null}
    </View>
  );
}
