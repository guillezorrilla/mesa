import { useBotChange } from '../../edit/useBotChange';
import type { Bots } from '../../useBots';
import type { SettingsWork } from './settingsWork';

/** The changes of the settings that show, each saved by itself, and the bot read again after it. */
export const useSettingsDraft = (bots: Bots, work: SettingsWork) =>
  useBotChange(work.detail, async (name) => {
    await bots.refresh();
    // Renamed, its old name has nothing to read.
    if (name === work.detail.name) await work.refresh();
  });
