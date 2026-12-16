import type { Bot } from '@mesa/core';
import { awaitsAnswer } from '@/features/sessions/answer/PromptCard';
import { useCommand } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';
import { type BotSession, homeOf } from '../useBots';
import { openWaits } from './openWaits';

/**
 * Everything the bot's panel shows of `bot`, read together with the sessions' looks: its record,
 * its items, its proposals, what its workers asked, and what of it waits on the person.
 */
export function useBotWork(bot: Bot, session: BotSession, sessions: readonly BotSession[]) {
  const { name } = bot;
  const home = homeOf(name, sessions);
  const detail = useCommand('bots.show', { name });
  const items = useCommand('bots.items', { name });
  const proposals = useCommand('bots.proposals', { name });
  const reports = useCommand('reports.questions', { session: home?.id ?? session.id });
  const advice = useCommand('advisor.log', { name });
  const refresh = () =>
    Promise.all([detail, items, proposals, reports, advice].map((read) => read.refresh())).then(
      () => {},
    );
  useSessionEvents(() => void refresh());
  return {
    bot,
    home,
    sessions,
    detail: detail.data,
    items: items.data,
    /** Why its items cannot be shown, with none read before. */
    failed: items.data ? undefined : items.error?.message,
    proposals: proposals.data,
    /** What it was asked as an advisor, newest first. */
    advice: advice.data ?? [],
    waits: openWaits({
      items: items.data,
      proposals: proposals.data,
      questions: reports.data?.questions,
      advice: advice.data,
      waiting: sessions.filter((row) => row.bot === name && awaitsAnswer(row)),
    }),
    refresh,
  };
}

export type BotWork = ReturnType<typeof useBotWork>;
