import type { Bot } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../../botName';
import { ScheduleTab } from './ScheduleTab';

/** Open Schedule without starting a Home session, even for a paused bot. */
export function BotScheduleDialog({
  bot,
  onClose,
  onChanged,
}: {
  bot: Bot;
  onClose: () => void;
  onChanged: () => void;
}) {
  const detail = useCommand('bots.show', { name: bot.name });
  const refresh = async () => {
    onChanged();
    await detail.refresh();
  };
  return (
    <ActionDialog
      testId="bot-schedule"
      size="medium"
      title={`${botLabel(bot.name)}'s schedule`}
      description={
        bot.paused
          ? 'This bot is paused. Its schedule waits until you resume it.'
          : 'Changes to this schedule are saved immediately.'
      }
      finished
      submit={{ label: 'Close', testId: 'close-schedule', disabled: false }}
      onCancel={onClose}
      onSubmit={onClose}
    >
      {detail.error ? (
        <RetryAlert
          title="Could not read the schedule"
          message={detail.error.message}
          onRetry={detail.refresh}
        />
      ) : (
        <ScheduleTab work={{ bot, detail: detail.data, refresh }} />
      )}
    </ActionDialog>
  );
}
