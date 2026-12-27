import type { PromptQuestion } from './pending.js';

// What a person has chosen so far for one question of a prompt card, on the desktop and the phone.

/** The options picked, by id, and what was typed. */
export type AnswerDraft = { options: string[]; text: string };

/** One question's answer, as `mesa answer --answers` takes it. */
export type QuestionAnswer = { option?: string; text?: string };

export const NO_ANSWER: AnswerDraft = { options: [], text: '' };

/** `draft` with option `id` pressed: one more or one less, or the only answer of a single choice. */
export function withOption({ multi }: PromptQuestion, draft: AnswerDraft, id: string): AnswerDraft {
  if (!multi) return { options: [id], text: '' };
  const options = draft.options.includes(id)
    ? draft.options.filter((o) => o !== id)
    : [...draft.options, id];
  return { ...draft, options };
}

/** `draft` with `text` typed, which takes the place of a single choice. */
export const withText = ({ multi }: PromptQuestion, draft: AnswerDraft, text: string) => ({
  options: multi || !text.trim() ? draft.options : [],
  text,
});

export const hasAnswer = (draft: AnswerDraft) =>
  draft.options.length > 0 || draft.text.trim() !== '';

export const toAnswer = ({ options, text }: AnswerDraft): QuestionAnswer => ({
  ...(options.length ? { option: options.join(',') } : {}),
  ...(text.trim() ? { text: text.trim() } : {}),
});

/** One draft per question, kept when the person goes back. */
export const startQuestions = (questions: PromptQuestion[]) => ({
  at: 0,
  drafts: questions.map(() => NO_ANSWER),
});

type Steps = ReturnType<typeof startQuestions>;

/** The current step and its actions. Only the last Next sends the answers. */
export function questionSteps(
  questions: PromptQuestion[],
  { at, drafts }: Steps,
  set: (steps: Steps) => void,
  onAnswer: (answers: QuestionAnswer[]) => void,
) {
  const question = questions[at];
  const draft = drafts[at] ?? NO_ANSWER;
  const last = at === questions.length - 1;
  const change = (to: AnswerDraft) =>
    set({ at, drafts: drafts.map((d, i) => (i === at ? to : d)) });
  return {
    at,
    question,
    draft,
    last,
    ready: hasAnswer(draft),
    pick: (id: string) => question && change(withOption(question, draft, id)),
    type: (text: string) => question && change(withText(question, draft, text)),
    back: () => set({ at: at - 1, drafts }),
    next: () => (last ? onAnswer(drafts.map(toAnswer)) : set({ at: at + 1, drafts })),
  };
}
