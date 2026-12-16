import { expect, test } from 'vitest';
import { botLabel, botName, nameFromGoal } from './botName';

test('a goal names a bot by its first telling words, with a number when that is taken', () => {
  expect(nameFromGoal('Keep the CI on main green', [])).toBe('keep-ci-main');
  expect(nameFromGoal('Keep the CI on main green', ['keep-ci-main', 'keep-ci-main-2'])).toBe(
    'keep-ci-main-3',
  );
  expect(nameFromGoal('the of and', [])).toBe('bot');
  const long = 'a'.repeat(60);
  const first = nameFromGoal(long, []);
  expect(nameFromGoal(long, [first]).length).toBeLessThanOrEqual(40);
});

test('what a person types becomes the slug, and reads back as a name', () => {
  expect(botName('CI watch!')).toBe('ci-watch');
  expect(botLabel('ci-watch')).toBe('Ci watch');
});
