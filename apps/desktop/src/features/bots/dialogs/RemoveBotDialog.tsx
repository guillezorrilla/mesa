import type { Bot } from '@mesa/core';
import { activeSession } from '@mesa/core/browser';
import { Archive, Square, Trash2 } from 'lucide-react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** Asks before a bot goes, and says what stops, what goes with it and what stays. */
export function RemoveBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const run = useRun();
  const { act, acting } = useAct();
  const label = botLabel(bot.name);
  const running = bots.sessions.filter(
    (row) => row.managed && row.bot === bot.name && activeSession(row),
  );
  const threads = running.filter((row) => row.managed && row.slack).length;
  const chats = running.filter((row) => row.managed && row.botChat).length;
  const workers = running.filter(
    (row) => row.managed && !row.home && !row.slack && !row.botChat,
  ).length;
  const stops = [
    running.length > workers + threads + chats && 'Its chat',
    chats > 0 && `${chats} separate ${chats === 1 ? 'chat' : 'chats'}`,
    threads > 0 && `${threads} Slack ${threads === 1 ? 'thread' : 'threads'}`,
    workers > 0 && `${workers} ${workers === 1 ? 'worker' : 'workers'}`,
  ].filter(Boolean);
  const close = () => bots.closeDialog();
  return (
    <ActionDialog
      testId="remove-bot-dialog"
      title={`Remove ${label}?`}
      description="You can make a bot with the same name later, and it finds its memory again."
      submit={{
        label: stops.length ? 'Stop and remove' : 'Remove',
        testId: 'remove-bot',
        disabled: acting,
        variant: 'destructive',
      }}
      onCancel={close}
      onSubmit={() =>
        void act(async () => {
          const removed = await run('bots.remove', { name: bot.name });
          if (!removed) return undefined;
          await bots.refresh();
          close();
          return said(`Removed ${label}`, removed);
        })
      }
    >
      <ul className="space-y-2.5 text-sm [&_svg]:mt-0.5 [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-muted-foreground [&>li]:flex [&>li]:gap-2.5">
        {stops.length > 0 && (
          <li>
            <Square aria-hidden /> {stops.join(' and ')}{' '}
            {workers > 1 || threads > 1 || chats > 1 || stops.length > 1 ? 'stop' : 'stops'} now.
          </li>
        )}
        <li>
          <Trash2 aria-hidden /> Its settings are deleted.
        </li>
        <li>
          <Archive aria-hidden />
          <span>
            Its memory note stays in your vault
            {bot.branch ? (
              <>
                , and its branch <code>{bot.branch}</code> stays in the repository
              </>
            ) : (
              ''
            )}
            .
          </span>
        </li>
      </ul>
    </ActionDialog>
  );
}
