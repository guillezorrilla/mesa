import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { useNavigate } from '@/lib/window/useNavigate';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** Asks before a bot's chat starts over; one in the middle of something is refused until it is cut off. */
export function FreshBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const navigate = useNavigate();
  const { act, acting } = useAct();
  const [refused, setRefused] = useState<string>();
  const label = botLabel(bot.name);
  return (
    <ActionDialog
      testId="fresh-bot-dialog"
      title={`Start ${label} fresh?`}
      description="A new chat with its purpose, memory and goals. The old chat is archived with its transcript."
      submit={{
        label: refused ? 'Start fresh anyway' : 'Start fresh',
        testId: 'fresh-bot',
        disabled: acting,
        variant: refused ? 'destructive' : 'default',
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          const reply = await call('bots.fresh', { name: bot.name, stop: Boolean(refused) });
          if (!reply.ok) {
            setRefused(reply.error.message);
            return undefined;
          }
          await bots.refresh();
          bots.closeDialog();
          navigate?.({ kind: 'session', id: reply.data.session });
          return said(`${label} starts fresh`, reply.data);
        })
      }
    >
      {refused && (
        <p role="alert" className="text-sm">
          {refused}. Starting anyway cuts off its turn, and waiting messages go to the new chat.
        </p>
      )}
    </ActionDialog>
  );
}
