import type { PrDetail, PrSince } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { History, type LucideIcon, MessageSquare, SquarePen, TriangleAlert } from 'lucide-react';
import type { ChangesView } from '../changes/usePrChanges';
import { undecided } from '../drafts';
import { whyAll } from '../standing';
import type { Thread } from '../threads/threadPlace';

export type Notice = {
  kind: 'since' | 'answers' | 'findings' | 'whole' | 'conflict';
  icon: LucideIcon;
  text: string;
};

/** "Kit Vale answered 2 comments of yours", when one person gave the newest answer to each. */
function answered(answers: readonly Thread[]) {
  const by = new Set(
    answers.map(({ comments }) => comments.filter((said) => said.new).at(-1)?.author),
  );
  const [who] = by;
  const comments = `${counted(answers.length, 'comment')} of yours`;
  return by.size === 1 && who ? `${who} answered ${comments}` : `New answers to ${comments}`;
}

/**
 * The one line over the diff: what is most useful to know of what shows, or none. What it leaves out is
 * said elsewhere: my drafts on Finish review, the findings beside the diff, a conflict beside the
 * title, and why every change shows in About.
 */
export function prNotice(
  pr: PrDetail,
  reading: {
    view: ChangesView;
    /** How many files are new since my review; not known until they are read. */
    fresh?: number;
    /** The threads of mine that were answered, while one of them was not gone to. */
    answers?: readonly Thread[];
    since?: PrSince | null;
  },
): Notice | undefined {
  const { view, fresh, answers } = reading;
  if (view === 'since') {
    const some = fresh === undefined ? '' : `, ${fresh} of ${counted(pr.files.length, 'file')}`;
    const text = `Only what ${pr.author} changed since your review${some}`;
    return { kind: 'since', icon: History, text };
  }
  if (answers) return { kind: 'answers', icon: MessageSquare, text: answered(answers) };
  const findings = undecided(pr).length;
  if (findings) {
    const text = `${counted(findings, 'finding')} from the agent to decide on. Only you can see ${findings === 1 ? 'it' : 'them'}.`;
    return { kind: 'findings', icon: SquarePen, text };
  }
  const whole = whyAll(reading.since);
  if (whole) return { kind: 'whole', icon: History, text: whole };
  if (pr.state === 'open' && pr.conflict) {
    const text = `It conflicts with ${pr.base}. ${pr.mine ? 'You have' : `${pr.author} has`} to update the branch before it can merge.`;
    return { kind: 'conflict', icon: TriangleAlert, text };
  }
  return undefined;
}
