import type { AdvisorCheck, Bot } from '@mesa/core';

export const isAdvisor = (bot: Bot) => !!(bot.advisorMode || bot.advisorLines);

export const modeLabels = {
  questions: 'Questions only',
  plans: 'Plan review',
  lead: 'Team lead',
} as const;

/** The bots that can advise another bot or a session (CONTEXT.md, Advisor). */
export const advisorsOf = (bots: readonly Bot[] | undefined) => (bots ?? []).filter(isAdvisor);

/** What `checks` is in words, as the CLI takes it: none for both. */
export const checksWord = (checks: readonly AdvisorCheck[] | undefined) =>
  (checks?.length === 1 && checks[0]) || '';
