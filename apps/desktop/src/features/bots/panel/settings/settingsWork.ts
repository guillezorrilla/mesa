import type { Bot } from '@mesa/core';
import type { BotDraft } from '../../edit/useBotChange';
import type { Bots } from '../../useBots';
import type { BotWork } from '../useBotWork';

/** What a page of settings is given: the bot as it was read, and how to read it again. */
export type SettingsWork = Pick<BotWork, 'bot' | 'refresh'> & {
  bot: Bot;
  detail: NonNullable<BotWork['detail']>;
};

/** What the page of a saved setting is given. */
export type PageProps = { bots: Bots; work: SettingsWork; draft: BotDraft };
