import type { Bot } from '@mesa/core';
import { awaitsAnswer } from '@/features/sessions/answer/PromptCard';
import { useCommand, useOptional } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { type BotSession, homeOf } from '../useBots';
import { openWaits } from './openWaits';
import { useBotDetail } from './useBotDetail';
import { useFixes } from './useFixes';

/**
 * Everything the bot's panel shows of `bot`, read together with the sessions' looks: its record,
 * its items, its proposals, what its workers asked, and what of it waits on the person.
 */
export function useBotWork(bot: Bot, sessions: readonly BotSession[]) {
  const { name } = bot;
  const home = homeOf(name, sessions);
  const detail = useBotDetail(bot);
  const items = useCommand('bots.items', { name });
  const proposals = useCommand('bots.proposals', { name });
  const reports = useCommand('reports.list');
  const advice = useCommand('advisor.log', { name });
  const company = useOptional('library.improvements', { bot: name });
  const reads = [detail, items, proposals, reports, advice, company];
  const refresh = () => Promise.all(reads.map((read) => read.refresh())).then(() => {});
  useSessionEvents(() => void refresh());
  useFixes(name, items.data, refresh);
  return {
    bot,
    home,
    sessions,
    detail: detail.data,
    /** Why its record and its note cannot be shown, with none read before. */
    detailFailed: detail.data ? undefined : detail.error?.message,
    items: items.data,
    /** Why its items cannot be shown, with none read before. */
    failed: items.data ? undefined : items.error?.message,
    proposals: proposals.data,
    /** What it was asked as an advisor, newest first. */
    advice: advice.data ?? [],
    /** What the company improved in it, until the person has seen and answered it. */
    improvements: company.data?.[0],
    waits: openWaits({
      improvements: company.data?.[0],
      items: items.data,
      proposals: proposals.data,
      // As the bot's row counts them: its Home's workers ask, and those of its Slack threads.
      questions: reports.data?.questions.filter(({ parent }) =>
        sessions.some((row) => row.id === parent && row.bot === name),
      ),
      advice: advice.data,
      waiting: sessions.filter((row) => row.bot === name && awaitsAnswer(row)),
    }),
    refresh,
  };
}

export type BotWork = ReturnType<typeof useBotWork>;
