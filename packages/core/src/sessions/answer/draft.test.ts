import { expect, test } from 'vitest';
import {
  hasAnswer,
  NO_ANSWER,
  type QuestionAnswer,
  questionSteps,
  startQuestions,
  toAnswer,
  withOption,
  withText,
} from './draft.js';

const one = { question: 'Which boat?', multi: false, options: [] };
const many = { ...one, multi: true };

test('a single choice is its option or its text, whichever came last', () => {
  const picked = withOption(one, withOption(one, NO_ANSWER, '1'), '2');
  expect(toAnswer(picked)).toEqual({ option: '2' });
  const typed = withText(one, picked, ' the dinghy ');
  expect(toAnswer(typed)).toEqual({ text: 'the dinghy' });
  expect(toAnswer(withOption(one, typed, '1'))).toEqual({ option: '1' });
  expect(hasAnswer(withText(one, NO_ANSWER, '  '))).toBe(false);
});

test('several choices add up, and a press again takes one back', () => {
  const both = withOption(many, withOption(many, NO_ANSWER, '1'), '3');
  expect(toAnswer(withText(many, both, 'a horn'))).toEqual({ option: '1,3', text: 'a horn' });
  expect(hasAnswer(withOption(many, withOption(many, both, '1'), '3'))).toBe(false);
});

test('going back replaces just that answer and sends both in order on the last step', () => {
  const questions = [one, many];
  let state = startQuestions(questions);
  const sent: QuestionAnswer[][] = [];
  const step = () =>
    questionSteps(
      questions,
      state,
      (next) => {
        state = next;
      },
      (answers) => sent.push(answers),
    );
  expect(step().ready).toBe(false);
  step().pick('1');
  step().next();
  step().pick('2');
  step().type(' a horn ');
  step().back();
  expect(step().draft.options).toEqual(['1']);
  step().type('the dinghy');
  step().next();
  expect(step().last).toBe(true);
  expect(sent).toEqual([]);
  step().next();
  expect(sent).toEqual([[{ text: 'the dinghy' }, { option: '2', text: 'a horn' }]]);
});
