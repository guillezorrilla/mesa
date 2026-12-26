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
