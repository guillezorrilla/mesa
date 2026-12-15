import type { SystemOneProvider } from './systemone.js';

// The four first-release decision sites (ADR-0019): what each asks a model, and when Mesa accepts
// the answer instead of abstaining.

export const DECISION_SITES = ['supervision', 'relevance', 'next-step', 'evidence'] as const;
export type DecisionSite = (typeof DECISION_SITES)[number];

/**
 * The sites where each model passed ADR-0019's frozen quality gate on the held-out split
 * (`docs/spikes/jev-clef-qualification.md`). How each site then runs is `siteMode`'s
 * (`site-mode.ts`), with the paired-workflow verdicts (PAIRED_PASSED in `measured.ts`).
 */
export const PASSED_GATE: Record<SystemOneProvider, readonly DecisionSite[]> = {
  jev: DECISION_SITES,
  clef: DECISION_SITES,
};
