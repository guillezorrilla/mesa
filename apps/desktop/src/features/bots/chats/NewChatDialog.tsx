import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { useChatStart } from './useChatStart';

/** Starts another chat with a bot, for one job, and shows it. What could not start stays typed here. */
export function NewChatDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const [text, setText] = useState('');
  const label = botLabel(bot.name);
  const show = (session: string) => {
    bots.closeDialog();
    bots.openView({ kind: 'session', id: session });
  };
  const chat = useChatStart({ show });
  return (
    <ActionDialog
      testId="new-chat-dialog"
      title={`New chat with ${label}`}
      description="For one job, apart from its Home chat. It starts with the bot's purpose, memory and goals, and nothing said in other chats."
      error={bot.paused ? `${label} is paused. Resume it to start a chat.` : chat.refused?.why}
      submit={{
        label: chat.label('Start chat'),
        testId: 'start-chat',
        disabled: chat.acting || Boolean(bot.paused) || !text.trim(),
      }}
      onCancel={() => {
        chat.cancel();
        bots.closeDialog();
      }}
      onSubmit={(form) => {
        const title = String(new FormData(form).get('title') ?? '').trim();
        chat.start(
          (yes) => call('bots.chatStart', { name: bot.name, text, title, yes }),
          (started, cancelled) => {
            if (cancelled)
              return { text: `${label} started the chat ${started.title}`, tone: 'confirmation' };
            show(started.session);
            return warningOf(started);
          },
        );
      }}
    >
      <div className="space-y-2">
        <Label htmlFor="new-chat-text">First message</Label>
        <Textarea
          autoFocus
          id="new-chat-text"
          rows={4}
          value={text}
          onChange={({ target }) => {
            setText(target.value);
            chat.changed();
          }}
        />
      </div>
      <div className="space-y-2">
        <Label htmlFor="new-chat-title">Title (optional)</Label>
        <Input
          id="new-chat-title"
          name="title"
          maxLength={60}
          placeholder="The first line of the message"
        />
      </div>
    </ActionDialog>
  );
}
