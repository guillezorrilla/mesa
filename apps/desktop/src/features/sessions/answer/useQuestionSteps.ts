import type { PromptQuestion } from '@mesa/core';
import {
  type AnswerDraft,
  hasAnswer,
  NO_ANSWER,
  type QuestionAnswer,
  toAnswer,
  withOption,
  withText,
} from '@mesa/core/browser';
import { useState } from 'react';

/**
 * The answers to a prompt's questions as they are picked: one question at a time, back and on,
 * and all of them given at once (`onAnswer`) at the end.
 */
export function useQuestionSteps(
  questions: PromptQuestion[],
  onAnswer: (answers: QuestionAnswer[]) => void,
) {
  const [at, setAt] = useState(0);
  const [drafts, setDrafts] = useState(() => questions.map(() => NO_ANSWER));
  const draft = drafts[at] ?? NO_ANSWER;
  const change = (to: AnswerDraft) => setDrafts(drafts.map((d, i) => (i === at ? to : d)));
  const question = questions[at];
  return {
    at,
    question,
    draft,
    last: at === questions.length - 1,
    ready: hasAnswer(draft),
    pick: (id: string) => question && change(withOption(question, draft, id)),
    type: (text: string) => question && change(withText(question, draft, text)),
    back: () => setAt(at - 1),
    next: () => (at < questions.length - 1 ? setAt(at + 1) : onAnswer(drafts.map(toAnswer))),
  };
}
