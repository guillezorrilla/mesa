import type { Bot } from '@mesa/core';
import { useRef, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { guardrailOf } from '@/features/sessions/dialogs/GuardrailDialog';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** Starts another chat with a bot, for one job, and shows it. What could not start stays typed here. */
export function NewChatDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const { act, acting } = useAct();
  const [text, setText] = useState('');
  const [refused, setRefused] = useState<{ why: string; asks: boolean; left?: string }>();
  // Cancelled while it starts: what comes of it is only said then.
  const cancelled = useRef(false);
  const label = botLabel(bot.name);
  const ready = refused?.left ? 'Open chat' : refused?.asks ? 'Start anyway' : 'Start chat';
  const show = (session: string) => {
    bots.closeDialog();
    bots.openView({ kind: 'session', id: session });
  };
  return (
    <ActionDialog
      testId="new-chat-dialog"
      title={`New chat with ${label}`}
      description="For one job, apart from its Home chat. It starts with the bot's purpose, memory and goals, and nothing said in other chats."
      error={bot.paused ? `${label} is paused. Resume it to start a chat.` : refused?.why}
      submit={{
        label: acting ? 'Starting...' : ready,
        testId: 'start-chat',
        disabled: acting || Boolean(bot.paused) || !text.trim(),
      }}
      onCancel={() => {
        cancelled.current = true;
        bots.closeDialog();
      }}
      onSubmit={(form) =>
        void act(async () => {
          // It started without the message, or nobody knows: starting again would make a second one.
          if (refused?.left) {
            show(refused.left);
            return undefined;
          }
          const title = String(new FormData(form).get('title') ?? '').trim();
          const yes = refused?.asks;
          const started = await call('bots.chatStart', { name: bot.name, text, title, yes });
          if (!started.ok) {
            if (cancelled.current) return { text: started.error.message, tone: 'alert' };
            // What it blocks outright is not started from here, whoever says yes.
            const asks = guardrailOf(started.error)?.verdict === 'ask';
            const left = (started.error.details as { session?: string } | undefined)?.session;
            setRefused({ why: started.error.message, asks, left });
            return undefined;
          }
          if (cancelled.current)
            return {
              text: `${label} started the chat ${started.data.title}`,
              tone: 'confirmation',
            };
          show(started.data.session);
          return warningOf(started.data);
        })
      }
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
            // The yes was for the words the guardrail read.
            if (!refused?.left) setRefused(undefined);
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
