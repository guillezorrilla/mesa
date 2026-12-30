import { AGENT_NAMES } from '@mesa/core/browser';
import { useAskAgent } from '@/features/models/useAskAgent';
import { useCall, useRun } from '@/lib/calls/useCommand';
import type { LinesPlace, PrAskTurn, PrRef } from '@/lib/client/projects/prs';
import { useProfileKeptLive } from '@/lib/profileKept';
import { prKey } from '../../prKey';
import { hasMoved } from '../threads/threadPlace';

/** What the agent answered about some lines, which only I see. */
export type Answer = {
  id: string;
  /** `outdated` once the branch changed under it. */
  place: LinesPlace & { outdated?: boolean };
  /** The pull request's head those lines are of. */
  head?: string;
  agent: string;
  /** The turns before this one, oldest first. */
  earlier?: (PrAskTurn & { agent: string })[];
} & PrAskTurn;

const NONE: Answer[] = [];

/** My questions to the project's agent, or the one I chose; the answers are kept on this machine until I close them. */
export function usePrAsks(
  pr: PrRef & { headSha?: string },
  agent: string | null | undefined,
  /** Reads the pull request again. */
  read: () => Promise<void>,
) {
  const { project, number, headSha } = pr;
  const call = useCall();
  const run = useRun();
  const agents = useAskAgent(
    'reviews',
    AGENT_NAMES.find((name) => name === agent),
  );
  const [answers, change] = useProfileKeptLive('pr-asks', prKey(pr), NONE);
  /** Puts a question, or asks for the summary; `cancel` ends it, with its agent. */
  const put = (
    cancel: AbortSignal,
    about?: { place: LinesPlace; text: string },
    earlier?: PrAskTurn[],
  ) => {
    const id = crypto.randomUUID();
    cancel.addEventListener('abort', () => run('prs.cancelAsk', { project, number, id }));
    return call('prs.ask', { project, number, id, about, agent: agents.picked, earlier });
  };
  return {
    answers: answers.map((each) =>
      hasMoved(each.head, headSha) ? { ...each, place: { ...each.place, outdated: true } } : each,
    ),
    /** Who is asked, once that is read; core says so when that agent cannot be. */
    who: agents.agent ? agents.name : undefined,
    agents,
    /**
     * Resolves to why there is no answer, or nothing once it is on its lines; `cancel` ends it, with no
     * more to say. One that follows up `after` takes its place, with it as an earlier turn.
     */
    ask: async (place: LinesPlace, text: string, cancel: AbortSignal, after?: Answer) => {
      const earlier = after && [
        ...(after.earlier ?? []),
        { question: after.question, answer: after.answer, agent: after.agent },
      ];
      const said = await put(cancel, { place, text }, earlier);
      if (!said.ok) return cancel.aborted ? '' : said.error.message;
      const { answer, agent, head } = said.data;
      if (hasMoved(head, headSha)) {
        await read();
        return 'The branch changed while you read, so the answer may be about other code. Look at the lines and ask again.';
      }
      const kept = {
        id: after?.id ?? crypto.randomUUID(),
        place,
        question: text,
        answer,
        agent,
        head: headSha,
        earlier,
      };
      change((last) =>
        after ? last.map((each) => (each.id === after.id ? kept : each)) : [...last, kept],
      );
      return undefined;
    },
    /**
     * Has my review's summary written from my drafts for `fill`, or resolves to why not; `cancel` ends
     * it, and nothing is filled in.
     */
    summary: async (fill: (words: string) => void, cancel: AbortSignal) => {
      const said = await put(cancel);
      if (cancel.aborted) return '';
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
