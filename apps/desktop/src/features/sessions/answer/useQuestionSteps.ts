import type { PromptQuestion } from '@mesa/core';
import { type QuestionAnswer, questionSteps, startQuestions } from '@mesa/core/browser';
import { useAnswerDraft } from './answerDraft';

type Steps = ReturnType<typeof startQuestions>;

/** What was picked and typed so far; the start when nothing is kept or it does not read. */
function kept(text: string, questions: PromptQuestion[]): Steps {
  try {
    if (text) return JSON.parse(text);
  } catch {
    // Not the steps of a prompt: start over.
  }
  return startQuestions(questions);
}

/** The steps of the prompt `to`, kept until it has its answer (usePendingPrompt). */
export function useQuestionSteps(
  to: string,
  questions: PromptQuestion[],
  onAnswer: (answers: QuestionAnswer[]) => void,
) {
  const [text, keep] = useAnswerDraft(to);
  const set = (steps: Steps) => keep(JSON.stringify(steps));
  return questionSteps(questions, kept(text, questions), set, onAnswer);
}
