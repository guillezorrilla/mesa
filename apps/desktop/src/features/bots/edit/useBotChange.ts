import type { BotCheck, BotDetail } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { BotChange } from '@/lib/client/bots/bots';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { checksWord } from '../advisor/advisors';
import { botName } from '../botName';

/** A bot's fields as the words `mesa bots set` takes, an empty one for what it does not have. */
const wordsOf = (bot: BotDetail) => ({
  name: bot.name,
  avatar: bot.avatar,
  purpose: bot.purpose,
  project: bot.project ?? '',
  agent: bot.agent as string,
  model: bot.model ?? '',
  effort: bot.effort ?? '',
  permissionMode: bot.permissionMode as string,
  workerModel: bot.workerModel ?? '',
  workerEffort: bot.workerEffort ?? '',
  maxWorkers: String(bot.maxWorkers),
  budgetUsdPerWeek: String(bot.budgetUsdPerWeek),
  skills: bot.skills.join(','),
  branchPrefix: bot.branchPrefix,
  showInSessions: String(bot.showInSessions),
  advisorMode: bot.advisorMode ?? ('' as const),
  advisorLines: bot.advisorLines ? String(bot.advisorLines) : '',
  advisor: bot.advisor ?? '',
  advisorChecks: checksWord(bot.advisorChecks),
  advises: (bot.advises ?? []).join(','),
});
type BotWords = Omit<ReturnType<typeof wordsOf>, 'advises'> & { advises: string | null };

/**
 * Edit bot's draft of `bot`: its fields as they are in the dialog, the ones that changed, and what
 * `mesa bots set --check` says of those: when each applies, which need the person's yes, or why it
 * cannot be. The CLI owns these rules; `checked` is none while it has not answered for this draft.
 */
export function useBotChange(bot: BotDetail) {
  const call = useCall();
  const was = wordsOf(bot);
  const [words, setWords] = useState<BotWords>(was);
  const change: BotChange = (Object.keys(was) as (keyof BotWords)[])
    .map((key) => [key, key === 'name' ? botName(words.name) : (words[key] ?? '').trim()] as const)
    .filter(([key, value]) => value !== was[key].trim());
  const text = JSON.stringify(change);
  const settled = useDebouncedValue(text, 200);
  const [answer, setAnswer] = useState<{ of: string; checked?: BotCheck; refused?: string }>();
  useEffect(() => {
    const asked = JSON.parse(settled) as BotChange;
    if (!asked.length) return;
    let current = true;
    void call('bots.check', { name: bot.name, change: asked }).then((reply) => {
      if (!current) return;
      setAnswer({
        of: settled,
        ...(reply.ok ? { checked: reply.data } : { refused: reply.error.message }),
      });
    });
    return () => {
      current = false;
    };
  }, [call, bot.name, settled]);
  const now = words.advises !== null && answer?.of === text ? answer : undefined;
  return {
    words,
    /** Puts `next` in the draft. */
    edit: (next: Partial<BotWords>) =>
      setWords((current) => ({
        ...current,
        ...next,
        ...(next.project === '' && current.advises === 'this' ? { advises: current.project } : {}),
      })),
    change,
    checked: now?.checked,
    refused: now?.refused,
  };
}
export type BotDraft = ReturnType<typeof useBotChange>;
