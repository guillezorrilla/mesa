import type { PrDetail, PrDraft, PrFinding } from '@mesa/core';
import { agentWord } from '@/features/models/agentWord';
import { hasMoved, type Place } from './threads/threadPlace';

/** The drafts that Finish review sends: mine, and the findings I kept. */
export const myDrafts = (pr: Pick<PrDetail, 'drafts'>) =>
  pr.drafts.filter((draft) => !draft.finding);

/** What an agent wrote and I have not decided on. */
export type Finding = PrDraft &
  Pick<Place, 'outdated'> & {
    finding: PrFinding;
    /** A finish kept it back, so it is in Mesa alone. */
    held: boolean;
  };

/**
 * The findings I have not decided on, the ones held back too: Finish review sends none. A held one
 * names the lines of its own head, so after a push it is on none.
 */
export function undecided(pr: Pick<PrDetail, 'drafts' | 'heldBack' | 'headSha'>): Finding[] {
  const of = (draft: PrDraft, held: boolean) =>
    draft.finding ? [{ ...draft, finding: draft.finding, held }] : [];
  return [
    ...pr.drafts.flatMap((draft) => of(draft, false)),
    ...pr.heldBack
      .flatMap((draft) => of(draft, true))
      .map((finding) =>
        hasMoved(finding.finding.head, pr.headSha) ? { ...finding, outdated: true } : finding,
      ),
  ];
}

/** The thread a draft, or a finding, answers. */
export const threadOf = (pr: Pick<PrDetail, 'threads'>, { replyTo }: PrDraft) =>
  replyTo === undefined ? undefined : pr.threads.find(({ id }) => id === replyTo);

/** Who wrote it; `who`, the project's agent, when Mesa did not keep that. */
export const writerOf = ({ finding }: Finding, who: string) =>
  finding.agent ? agentWord(finding.agent) : who;

/** `findings` with each after the one it answers, as a provider takes no answer to what is not there. */
export function keepingOrder(findings: readonly Finding[]): Finding[] {
  const depth = ({ replyTo }: Finding): number => {
    const answered = findings.find(({ id }) => id === replyTo);
    return answered ? depth(answered) + 1 : 0;
  };
  return [...findings].sort((a, b) => depth(a) - depth(b));
}
