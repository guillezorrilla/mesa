import { useCall } from '@/lib/calls/useCommand';
import type { LinesPlace, PrRef } from '@/lib/client/projects/prs';
import { useProfileKeptLive } from '@/lib/profileKept';
import { prKey } from '../../prKey';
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
/** The agents that can be held to answering only (rust/mesa-core/src/agents/ask.rs). */
const ASKABLE = ['claude', 'codex'];

/** My questions to the project's agent; its answers are kept on this machine until I close them. */
export function usePrAsks(pr: PrRef & { headSha?: string }, agent: string | null | undefined) {
  const { project, number, headSha } = pr;
  const call = useCall();
  const [answers, change] = useProfileKeptLive('pr-asks', prKey(pr), NONE);
  return {
    answers: answers.map((each) =>
      each.head && headSha && each.head !== headSha
        ? { ...each, place: { ...each.place, outdated: true } }
        : each,
    ),
    /** Who is asked; none when the project's agent cannot be. */
    who: agent && ASKABLE.includes(agent) ? agentWord(agent) : undefined,
    /** Resolves to why there is no answer, or nothing once it is on its lines. */
    ask: async (place: LinesPlace, text: string) => {
      const said = await call('prs.ask', { project, number, about: { place, text } });
      if (!said.ok) return said.error.message;
      const answer = { ...said.data, id: crypto.randomUUID(), place, question: text };
      change((last) => [...last, { ...answer, ...(headSha ? { head: headSha } : {}) }]);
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
