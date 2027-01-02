import { expect, test } from 'vitest';
import { promptQuestion } from './answerDraft';

test("what is typed to a prompt is for that session's question only, though numbers repeat", () => {
  const prompt = (summary: string) =>
    ({
      status: 'pending',
      session: 'aaaaaaaa',
      id: '0',
      kind: 'permission',
      summary,
      options: [] as never[],
      freeText: true,
    }) as const;
  const first = promptQuestion('aaaaaaaa', prompt('Run the tests?'));
  expect(promptQuestion('aaaaaaaa', prompt('Run the tests?'))).toBe(first);
  expect(promptQuestion('bbbbbbbb', prompt('Run the tests?'))).not.toBe(first);
  expect(promptQuestion('aaaaaaaa', prompt('Delete the table?'))).not.toBe(first);
});
