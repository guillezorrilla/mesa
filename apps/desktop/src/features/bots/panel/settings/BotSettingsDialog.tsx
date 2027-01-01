import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import { useBotSchedule } from '../schedule/useBotSchedule';
import { BotSettings } from './BotSettings';
import type { SettingsPage, SettingsView } from './pages';

/** A bot's settings with no Home to show them beside: one that was never started. */
export function BotSettingsDialog(props: { bots: Bots; bot: Bot; page?: SettingsPage }) {
  const { bots, bot } = props;
  const { detail, refresh } = useBotSchedule(bot, () => void bots.refresh());
  const [view, setView] = useState<SettingsView>(props.page ?? 'all');
  return (
    <ActionDialog
      testId="bot-settings-dialog"
      size="medium"
      title={`${botLabel(bot.name)}'s settings`}
      description="Each change is saved as you make it."
      finished
      kept
      submit={{ label: 'Close', testId: 'close-bot-settings', disabled: false }}
      onCancel={() => bots.closeDialog()}
    >
      <BotSettings
        bots={bots}
        work={{ bot, detail: detail.data, detailFailed: detail.error?.message, refresh }}
        view={view}
        onView={setView}
      />
    </ActionDialog>
  );
}
