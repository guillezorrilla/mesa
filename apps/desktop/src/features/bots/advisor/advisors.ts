import type { AdvisorCheck, Bot } from '@mesa/core';

/** The bots that can advise another bot or a session (CONTEXT.md, Advisor), by name. */
export const advisorsOf = (bots: readonly Bot[] | undefined) =>
  (bots ?? []).filter(({ advisorLines }) => advisorLines).map(({ name }) => name);

/** What `checks` is in words, as the CLI takes it: none for both. */
export const checksWord = (checks: readonly AdvisorCheck[] | undefined) =>
  (checks?.length === 1 && checks[0]) || '';
