import type { PendingPrompt } from '@mesa/core';
import { useKept, writeKept } from '@/lib/keptValue';
import { nameHash } from '@/lib/text/nameColor';

/** What is typed to the question `id` (a gate, a prompt, a worker's question, an advice) is kept by it alone. */
const keyOf = (id: string) => `mesa.answer.${id}`;

/**
 * The question a session's prompt is, for what is typed to it. Codex and Antigravity number theirs
 * from the start again in each process, so the session and the words tell it from another.
 */
export const promptQuestion = (
  session: string,
  prompt: Extract<PendingPrompt, { status: 'pending' }>,
) => {
  const words = JSON.stringify([prompt.summary, prompt.plan, prompt.questions]);
  return `${session}.${prompt.id}.${nameHash(words)}`;
};

/** What is typed to the question `id` and not sent, and its setter. */
export function useAnswerDraft(id: string) {
  const [kept, keep] = useKept(keyOf(id));
  return [kept ?? '', (next: string) => keep(next || undefined)] as const;
}

/** The question `id` has its answer, this or another: nothing is kept for it. */
export const forgetAnswer = (id: string) => writeKept(keyOf(id), undefined);
