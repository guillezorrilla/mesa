import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { botLabel, botName } from '../botName';
import type { Bots } from '../useBots';

/** Asks for a bot's new name. */
export function RenameBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const { act, acting } = useAct();
  const [typed, setTyped] = useState(botLabel(bot.name));
  const [refused, setRefused] = useState<string>();
  const name = botName(typed);
  return (
    <ActionDialog
      testId="rename-bot-dialog"
      title={`Rename ${botLabel(bot.name)}`}
      description="Its chat, its memory and its work stay with it."
      error={refused}
      submit={{
        label: 'Rename',
        testId: 'rename-bot',
        disabled: acting || !name || name === bot.name,
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          const reply = await call('bots.set', { name: bot.name, change: [['name', name]] });
          if (!reply.ok) {
            setRefused(reply.error.message);
            return undefined;
          }
          await bots.refresh();
          bots.closeDialog();
          return undefined;
        })
      }
    >
      <div className="grid gap-2">
        <Label htmlFor="rename-bot-name">Name</Label>
        <Input
          id="rename-bot-name"
          autoFocus
          value={typed}
          onChange={({ target }) => {
            setTyped(target.value);
            setRefused(undefined);
          }}
        />
      </div>
    </ActionDialog>
  );
}
