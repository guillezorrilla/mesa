import type { PrDetail } from '@mesa/core';

/** The drafts that Finish review sends: mine, and the findings I kept. */
export const myDrafts = (pr: Pick<PrDetail, 'drafts'>) =>
  pr.drafts.filter((draft) => !draft.finding);

/** How many findings I have not decided on, the ones held back too: Finish review sends none. */
export const undecided = (pr: Pick<PrDetail, 'drafts' | 'heldBack'>) =>
  pr.drafts.length - myDrafts(pr).length + pr.heldBack.length;
