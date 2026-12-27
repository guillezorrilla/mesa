import {
  type PromptQuestion,
  type QuestionAnswer,
  questionSteps,
  startQuestions,
} from '@mesa/core/phone';
import { useState } from 'react';

export function useQuestionSteps(
  questions: PromptQuestion[],
  onAnswer: (answers: QuestionAnswer[]) => void,
) {
  const [steps, setSteps] = useState(() => startQuestions(questions));
  return questionSteps(questions, steps, setSteps, onAnswer);
}
