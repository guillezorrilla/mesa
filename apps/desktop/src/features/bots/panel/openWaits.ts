import type { Advice, BotImprovements, BotItems, BotProposal, Question } from '@mesa/core';
import type { BotSession } from '../useBots';

/** How long a settled proposal stays, for its Undo or Ask again. */
const SETTLED_MS = 24 * 60 * 60_000;

/**
 * What waits on the person: the items, the prompts and questions no item has, the proposals, what
 * an advisor left to them, and what the company's improvement asks a yes for.
 */
export function openWaits(of: {
  items?: BotItems;
  proposals?: readonly BotProposal[];
  questions?: readonly Question[];
  /** What the bot, as an advisor, was asked. */
  advice?: readonly Advice[];
  waiting: readonly BotSession[];
  /** Only what needs a yes counts; the rest of it is news. */
  improvements?: BotImprovements;
}) {
  const items = of.items?.needsYou ?? [];
  // What one put aside asks is its own too, and waits with it.
  const open = of.items && [items, of.items.inProgress, of.items.findings ?? [], of.items.planned];
  const needs = (open ?? []).flat().flatMap((item) => item.needs);
  const prompts = of.waiting.filter(
    (row) => !needs.some((need) => need.kind === 'prompt' && need.session === row.id),
  );
  const questions = (of.questions ?? []).filter(
    ({ id, answeredAt }) =>
      !answeredAt && !needs.some((need) => need.kind === 'question' && need.question.id === id),
  );
  const proposals = (of.proposals ?? []).filter(({ state }) => state === 'open');
  const advice = (of.advice ?? []).filter(
    (entry, at, all) =>
      entry.state === 'needs-you' &&
      !entry.person &&
      // Newest first: a pull request reviewed again waits by its last review only.
      !(entry.pr && all.slice(0, at).some((e) => e.pr === entry.pr && e.project === entry.project)),
  );
  return {
    items,
    prompts,
    questions,
    proposals,
    advice,
    count:
      advice.length +
      items.length +
      prompts.length +
      questions.length +
      proposals.length +
      (of.improvements?.waits.length ? 1 : 0),
  };
}

/** The proposals answered within a day that still offer something: Undo, or Ask again. */
export const settledProposals = (proposals: readonly BotProposal[] | undefined, now: number) =>
  (proposals ?? []).filter(
    ({ state, answeredAt }) =>
      (state === 'applied' || state === 'expired') &&
      now - Date.parse(answeredAt ?? '') < SETTLED_MS,
  );
