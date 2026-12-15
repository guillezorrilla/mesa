import { z } from 'zod';
import { MesaError } from '../lib/result.js';
import { namesOf } from './rules.js';
import { type Answer, AnswerSchema, type Question } from './types.js';

/** A backend's answers, used only when they answer exactly these questions, in order. */
export function checked(questions: Question[], raw: unknown): Answer[] {
  const answers = z.array(AnswerSchema).length(questions.length).parse(raw);
  const fits = (q: Question, a: Answer) => {
    if (a.id !== q.id || a.kind !== q.kind) return false;
    if (q.kind === 'Noul' || a.kind === 'Noul') return true;
    const names = namesOf(q);
    const ps = Object.values(a.probabilities);
    return (
      ps.length === names.length &&
      names.every((n) => Object.hasOwn(a.probabilities, n)) &&
      Math.abs(ps.reduce((x, y) => x + y, 0) - 1) < 1e-6 &&
      (a.kind === 'Score' || names.includes(a.answer))
    );
  };
  if (!questions.every((q, i) => answers[i] && fits(q, answers[i]))) {
    throw new MesaError('internal', 'the backend answered other questions');
  }
  return answers;
}
