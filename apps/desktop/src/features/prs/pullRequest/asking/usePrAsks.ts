import { useCall, useRun } from '@/lib/calls/useCommand';
import type { LinesPlace, PrRef } from '@/lib/client/projects/prs';
import { useProfileKeptLive } from '@/lib/profileKept';
import { prKey } from '../../prKey';
import { hasMoved } from '../threads/threadPlace';
import { agentWord } from './agentWord';

/** What the agent answered about some lines, which only I see. */
export type Answer = {
  id: string;
  /** `outdated` once the branch changed under it. */
  place: LinesPlace & { outdated?: boolean };
  /** The pull request's head those lines are of. */
  head?: string;
  question: string;
  answer: string;
  agent: string;
};

const NONE: Answer[] = [];

/** My questions to the project's agent; its answers are kept on this machine until I close them. */
export function usePrAsks(
  pr: PrRef & { headSha?: string },
  agent: string | null | undefined,
  /** Reads the pull request again. */
  read: () => Promise<void>,
) {
  const { project, number, headSha } = pr;
  const call = useCall();
  const run = useRun();
  const [answers, change] = useProfileKeptLive('pr-asks', prKey(pr), NONE);
  return {
    answers: answers.map((each) =>
      hasMoved(each.head, headSha) ? { ...each, place: { ...each.place, outdated: true } } : each,
    ),
    /** Who is asked, once that is read; core says so when that agent cannot be. */
    who: agent ? agentWord(agent) : undefined,
    /**
     * Resolves to why there is no answer, or nothing once it is on its lines; `cancel` ends it, with no
     * more to say.
     */
    ask: async (place: LinesPlace, text: string, cancel: AbortSignal) => {
      const id = crypto.randomUUID();
      cancel.addEventListener('abort', () => run('prs.cancelAsk', { project, number, id }));
      const said = await call('prs.ask', { project, number, about: { place, text, id } });
      if (!said.ok) return cancel.aborted ? '' : said.error.message;
      const { answer, agent, head } = said.data;
      if (hasMoved(head, headSha)) {
        await read();
        return 'The branch changed while you read, so the answer may be about other code. Look at the lines and ask again.';
      }
      const kept = { id: crypto.randomUUID(), place, question: text, answer, agent, head: headSha };
      change((last) => [...last, kept]);
      return undefined;
    },
    /** Has my review's summary written from my drafts for `fill`, or resolves to why not. */
    summary: async (fill: (words: string) => void) => {
      const said = await call('prs.ask', { project, number });
      if (!said.ok) return said.error.message;
      fill(said.data.answer);
      return undefined;
    },
    close: (id: string) =>
      change((last) => {
        const left = last.filter((each) => each.id !== id);
        return left.length ? left : undefined;
      }),
  };
}

export type PrAsks = ReturnType<typeof usePrAsks>;
