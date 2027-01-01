import type { BotSuggestion } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { said } from '@/components/status/Toast';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import type { RunsWith } from '@/features/models/modelItems';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useBotsTourContext } from '../tour/useBotsTour';
import type { Bots } from '../useBots';
import type { NewBot } from './useNewBot';

/**
 * Makes the bot that New bot has filled in, from whatever it started from, and opens its chat; and
 * dismisses a suggestion.
 */
export function useCreateBot(bots: Bots, bot: NewBot, runsWith: RunsWith) {
  const run = useRun();
  const { act, acting } = useAct();
  const scheduler = useScheduler();
  const tour = useBotsTourContext();
  /** A rule switched on needs the scheduler, which Create installs first. */
  const installs = bot.on.length > 0 && scheduler.missing !== undefined;
  const create = () =>
    void act(async () => {
      const { item, name, project, suggestion, template } = bot;
      if (!bot.ready) return undefined;
      if (installs && !(await scheduler.install())) return undefined;
      const goal = bot.goal.trim();
      const given = {
        name: bot.name,
        avatar: bot.chosenAvatar,
        project: project === GENERAL_PROJECT ? undefined : project,
        agent: runsWith.agent || undefined,
        model: runsWith.model || undefined,
      };
      const start = { ...given, goal, enable: bot.on, connectLater: bot.later };
      const seen = bot.company.look?.id;
      const made = item
        ? seen && (await run('library.install', { item, name, project: given.project, seen }))
        : suggestion
          ? await run('bots.accept', { ...start, id: suggestion.id })
          : template
            ? await run('bots.createFrom', {
                ...start,
                template: template.id,
                others: bot.others,
                advisorMode: bot.advisorMode,
                defaultsOn:
                  template.rules.some((rule) => rule.monitor) || template.id === 'ticket-triage',
                schedules: bot.schedules,
                updateTickets: bot.updateTickets,
                overview: bot.overview,
                watch: bot.watch.trim() || undefined,
                sources: bot.monitor ? bot.sources : undefined,
                view: bot.view || undefined,
                advises:
                  bot.advisor && bot.advises !== 'this' ? (bot.advises ?? undefined) : undefined,
              })
            : await run('bots.create', { ...given, goal, others: bot.others });
      if (!made) {
        // The library's text may have changed since it was read.
        if (item) bot.company.again();
        return undefined;
      }
      await bots.refresh();
      bots.closeDialog();
      tour?.made(made.name);
      void bots.openChat(made.name);
      return undefined;
    });
  const dismiss = ({ id, template }: BotSuggestion) =>
    void act(async () => {
      if (!(await run('bots.dismiss', { id }))) return undefined;
      bot.choose({ kind: 'sessions' });
      await bot.look.refresh();
      return said(`Dismissed ${template.name}. It stays away for 90 days.`, {});
    });
  return { scheduler, installs, acting, create, dismiss };
}
